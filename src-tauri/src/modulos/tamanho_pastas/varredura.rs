//! Motor de varredura de pastas (Windows).
//!
//! Características:
//! - lê cada pasta com `GetFileInformationByHandleEx(FileIdBothDirectoryInfo)`, que devolve
//!   numa única chamada nome, atributos, tamanho lógico, tamanho alocado (em disco real,
//!   já considerando compressão/esparsos), tag de reparse e ID do arquivo;
//! - caminhos longos com `\\?\` e `\\?\UNC\`;
//! - não desce em links simbólicos e junções (evita laços e contagem dupla);
//! - deduplica hard links pelo ID do arquivo;
//! - subpastas processadas em paralelo (rayon), com cancelamento a cada pasta.

use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BinaryHeap, HashSet};
use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;


#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Estado {
    Concluido,
    SemAcesso,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoLink {
    Simbolico,
    Juncao,
}

/// Uma pasta já varrida. Arquivos não são guardados um a um (economia de memória):
/// só os totais diretos e, opcionalmente, a lista global dos maiores.
#[derive(Debug)]
pub struct No {
    pub nome: String,
    pub tamanho: u64,
    pub em_disco: u64,
    pub arquivos: u64,
    pub pastas: u64,
    pub arquivos_diretos: u64,
    pub tamanho_diretos: u64,
    pub em_disco_diretos: u64,
    pub modificado_ms: i64,
    pub estado: Estado,
    /// Se esta entrada é um link/junção (não foi percorrida).
    pub link: Option<TipoLink>,
    /// Ordenados do maior para o menor tamanho.
    pub filhos: Vec<No>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ArquivoGrande {
    pub caminho: String,
    pub tamanho: u64,
    pub em_disco: u64,
    pub modificado_ms: i64,
}

pub struct Opcoes {
    /// Quantos maiores arquivos guardar (0 = não listar).
    pub max_maiores: usize,
}

/// Sinais de controle vindos de quem chamou (tarefa do Tauri ou testes).
pub struct Sinais<'a> {
    /// Devolve `true` se a varredura deve parar (pode bloquear enquanto pausada).
    pub cancelar: &'a (dyn Fn() -> bool + Sync),
    /// Chamado a cada pasta: (pastas, arquivos, bytes, caminho atual).
    pub progresso: &'a (dyn Fn(u64, u64, u64, &str) + Sync),
}

pub struct Resultado {
    pub raiz: No,
    pub raiz_exibicao: String,
    pub maiores: Vec<ArquivoGrande>,
    pub sem_acesso: u64,
}

#[derive(Debug)]
pub enum ErroVarredura {
    Cancelada,
    RaizInvalida(String),
}

struct Estado_ {
    opcoes: Opcoes,
    vistos: Vec<Mutex<HashSet<i64>>>,
    maiores: Mutex<BinaryHeap<Reverse<(u64, String, u64, i64)>>>,
    n_pastas: AtomicU64,
    n_arquivos: AtomicU64,
    n_bytes: AtomicU64,
    n_sem_acesso: AtomicU64,
}

const FATIAS: usize = 64;

impl Estado_ {
    /// Devolve `true` se o arquivo ainda não foi contado (primeira vez que vemos o ID).
    fn primeira_vez(&self, id: i64) -> bool {
        let fatia = (id as u64 as usize).wrapping_mul(0x9E37_79B9) % FATIAS;
        self.vistos[fatia].lock().unwrap().insert(id)
    }

    fn talvez_maior(&self, caminho: impl FnOnce() -> String, tamanho: u64, em_disco: u64, modificado_ms: i64) {
        let max = self.opcoes.max_maiores;
        if max == 0 {
            return;
        }
        let mut heap = self.maiores.lock().unwrap();
        if heap.len() >= max {
            if let Some(Reverse((menor, ..))) = heap.peek() {
                if tamanho <= *menor {
                    return;
                }
            }
            heap.pop();
        }
        heap.push(Reverse((tamanho, caminho(), em_disco, modificado_ms)));
    }
}

/// Converte um caminho do usuário para a forma estendida `\\?\` (ou `\\?\UNC\`).
pub fn caminho_estendido(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if s.starts_with(r"\\?\") {
        return p.to_path_buf();
    }
    if let Some(resto) = s.strip_prefix(r"\\") {
        return PathBuf::from(format!(r"\\?\UNC\{resto}"));
    }
    PathBuf::from(format!(r"\\?\{s}"))
}

/// Remove o prefixo `\\?\` para exibição.
pub fn caminho_exibicao(p: &Path) -> String {
    let s = p.to_string_lossy();
    if let Some(r) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{r}")
    } else if let Some(r) = s.strip_prefix(r"\\?\") {
        r.to_string()
    } else {
        s.into_owned()
    }
}

pub fn varrer(raiz: &Path, opcoes: Opcoes, sinais: &Sinais) -> Result<Resultado, ErroVarredura> {
    let absoluto = std::path::absolute(raiz).map_err(|e| ErroVarredura::RaizInvalida(e.to_string()))?;
    let meta = std::fs::metadata(&absoluto)
        .map_err(|e| ErroVarredura::RaizInvalida(format!("{}: {e}", absoluto.display())))?;
    if !meta.is_dir() {
        return Err(ErroVarredura::RaizInvalida(format!("{} não é uma pasta", absoluto.display())));
    }
    sistema::suprimir_dialogos();

    let est = Estado_ {
        opcoes,
        vistos: (0..FATIAS).map(|_| Mutex::new(HashSet::new())).collect(),
        maiores: Mutex::new(BinaryHeap::new()),
        n_pastas: AtomicU64::new(0),
        n_arquivos: AtomicU64::new(0),
        n_bytes: AtomicU64::new(0),
        n_sem_acesso: AtomicU64::new(0),
    };
    let estendido = caminho_estendido(&absoluto);
    let nome = caminho_exibicao(&absoluto);
    let raiz_no = varrer_pasta(&estendido, nome, &est, sinais)?;

    let mut maiores: Vec<ArquivoGrande> = est
        .maiores
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|Reverse((tamanho, caminho, em_disco, modificado_ms))| ArquivoGrande {
            caminho,
            tamanho,
            em_disco,
            modificado_ms,
        })
        .collect();
    maiores.sort_by(|a, b| b.tamanho.cmp(&a.tamanho));

    Ok(Resultado {
        raiz: raiz_no,
        raiz_exibicao: caminho_exibicao(&absoluto),
        maiores,
        sem_acesso: est.n_sem_acesso.load(Ordering::Relaxed),
    })
}

fn varrer_pasta(caminho: &Path, nome: String, est: &Estado_, sinais: &Sinais) -> Result<No, ErroVarredura> {
    if (sinais.cancelar)() {
        return Err(ErroVarredura::Cancelada);
    }
    let mut no = No {
        nome,
        tamanho: 0,
        em_disco: 0,
        arquivos: 0,
        pastas: 0,
        arquivos_diretos: 0,
        tamanho_diretos: 0,
        em_disco_diretos: 0,
        modificado_ms: 0,
        estado: Estado::Concluido,
        link: None,
        filhos: Vec::new(),
    };

    let entradas = match sistema::listar(caminho) {
        Ok(e) => e,
        Err(_) => {
            no.estado = Estado::SemAcesso;
            est.n_sem_acesso.fetch_add(1, Ordering::Relaxed);
            return Ok(no);
        }
    };

    let mut subpastas: Vec<(PathBuf, String, i64)> = Vec::new();
    let mut links: Vec<No> = Vec::new();
    for e in entradas {
        if e.nome == "." || e.nome == ".." {
            continue;
        }
        if e.eh_pasta {
            if let Some(tipo) = e.link {
                links.push(No {
                    nome: e.nome,
                    tamanho: 0,
                    em_disco: 0,
                    arquivos: 0,
                    pastas: 0,
                    arquivos_diretos: 0,
                    tamanho_diretos: 0,
                    em_disco_diretos: 0,
                    modificado_ms: e.modificado_ms,
                    estado: Estado::Concluido,
                    link: Some(tipo),
                    filhos: Vec::new(),
                });
            } else {
                subpastas.push((caminho.join(&e.nome), e.nome, e.modificado_ms));
            }
            continue;
        }
        // Arquivo: hard links contam só na primeira ocorrência (quando há ID).
        if let Some(id) = e.id {
            if !est.primeira_vez(id) {
                continue;
            }
        }
        no.arquivos_diretos += 1;
        no.tamanho_diretos += e.tamanho;
        no.em_disco_diretos += e.em_disco;
        est.talvez_maior(
            || caminho_exibicao(&caminho.join(&e.nome)),
            e.tamanho,
            e.em_disco,
            e.modificado_ms,
        );
    }

    let pastas_ate_agora = est.n_pastas.fetch_add(1, Ordering::Relaxed) + 1;
    let arquivos_ate_agora = est.n_arquivos.fetch_add(no.arquivos_diretos, Ordering::Relaxed) + no.arquivos_diretos;
    let bytes_ate_agora = est.n_bytes.fetch_add(no.tamanho_diretos, Ordering::Relaxed) + no.tamanho_diretos;
    (sinais.progresso)(pastas_ate_agora, arquivos_ate_agora, bytes_ate_agora, &caminho_exibicao(caminho));

    let filhos: Vec<No> = subpastas
        .into_par_iter()
        .map(|(p, nome, modificado)| {
            varrer_pasta(&p, nome, est, sinais).map(|mut n| {
                n.modificado_ms = modificado;
                n
            })
        })
        .collect::<Result<_, _>>()?;

    no.tamanho = no.tamanho_diretos;
    no.em_disco = no.em_disco_diretos;
    no.arquivos = no.arquivos_diretos;
    for f in &filhos {
        no.tamanho += f.tamanho;
        no.em_disco += f.em_disco;
        no.arquivos += f.arquivos;
        no.pastas += f.pastas + 1;
    }
    no.pastas += links.len() as u64;
    no.filhos = filhos;
    no.filhos.extend(links);
    no.filhos.sort_by(|a, b| b.tamanho.cmp(&a.tamanho).then_with(|| a.nome.cmp(&b.nome)));
    Ok(no)
}

/// Remove da árvore a pasta em `idx` (índices a partir de `no`) e desconta os totais
/// de todos os ancestrais. Devolve o nó removido.
pub fn remover_pasta(no: &mut No, idx: &[usize]) -> Option<No> {
    let (&primeiro, resto) = idx.split_first()?;
    let removido = if resto.is_empty() {
        if primeiro >= no.filhos.len() {
            return None;
        }
        no.filhos.remove(primeiro)
    } else {
        remover_pasta(no.filhos.get_mut(primeiro)?, resto)?
    };
    // Cada ancestral desconta os totais do nó removido.
    no.tamanho = no.tamanho.saturating_sub(removido.tamanho);
    no.em_disco = no.em_disco.saturating_sub(removido.em_disco);
    no.arquivos = no.arquivos.saturating_sub(removido.arquivos);
    no.pastas = no.pastas.saturating_sub(removido.pastas + 1);
    Some(removido)
}

/// Remove um arquivo (pelos nomes das pastas até ele, relativos a `no`) e desconta
/// tamanho/contagem da pasta que o contém e dos ancestrais.
pub fn remover_arquivo(no: &mut No, componentes: &[&str], tamanho: u64, em_disco: u64) -> bool {
    match componentes {
        [] => false,
        [_arquivo] => {
            if no.arquivos_diretos == 0 {
                return false;
            }
            no.arquivos_diretos -= 1;
            no.tamanho_diretos = no.tamanho_diretos.saturating_sub(tamanho);
            no.em_disco_diretos = no.em_disco_diretos.saturating_sub(em_disco);
            no.arquivos -= 1;
            no.tamanho = no.tamanho.saturating_sub(tamanho);
            no.em_disco = no.em_disco.saturating_sub(em_disco);
            true
        }
        [pasta, resto @ ..] => {
            let Some(filho) = no.filhos.iter_mut().find(|f| f.nome.eq_ignore_ascii_case(pasta)) else {
                return false;
            };
            if !remover_arquivo(filho, resto, tamanho, em_disco) {
                return false;
            }
            no.arquivos = no.arquivos.saturating_sub(1);
            no.tamanho = no.tamanho.saturating_sub(tamanho);
            no.em_disco = no.em_disco.saturating_sub(em_disco);
            true
        }
    }
}

/// Uma entrada de pasta, independente da API usada para lê-la.
pub struct Entrada {
    pub nome: String,
    pub eh_pasta: bool,
    pub link: Option<TipoLink>,
    pub tamanho: u64,
    pub em_disco: u64,
    pub modificado_ms: i64,
    pub id: Option<i64>,
}

const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
const IO_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;

/// Só links "de verdade" não são percorridos. Outros reparse points (OneDrive/arquivos na
/// nuvem, deduplicação etc.) são pastas normais e devem ser varridos.
fn tipo_link(atributos: u32, tag: u32) -> Option<TipoLink> {
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    if atributos & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
        return None;
    }
    match tag {
        IO_REPARSE_TAG_SYMLINK => Some(TipoLink::Simbolico),
        IO_REPARSE_TAG_MOUNT_POINT => Some(TipoLink::Juncao),
        _ => None,
    }
}

/// FILETIME (100 ns desde 1601) → milissegundos Unix.
fn filetime_para_ms(ft: i64) -> i64 {
    if ft <= 0 {
        0
    } else {
        (ft - 116_444_736_000_000_000) / 10_000
    }
}

#[cfg(windows)]
mod sistema {
    use super::{filetime_para_ms, tipo_link, Entrada};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FileIdBothDirectoryInfo, FileIdBothDirectoryRestartInfo,
        GetFileInformationByHandleEx, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_BOTH_DIR_INFO,
        FILE_LIST_DIRECTORY, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Diagnostics::Debug::{
        SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOOPENFILEERRORBOX,
    };

    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;

    pub fn suprimir_dialogos() {
        unsafe {
            SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX);
        }
    }

    struct Handle(windows_sys::Win32::Foundation::HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    pub fn listar(pasta: &Path) -> std::io::Result<Vec<Entrada>> {
        match listar_por_id(pasta) {
            Ok(v) => Ok(v),
            // Alguns sistemas de arquivos/compartilhamentos não suportam a classe por ID.
            Err(e) if e.raw_os_error() == Some(87) || e.raw_os_error() == Some(50) => listar_std(pasta),
            Err(e) => Err(e),
        }
    }

    fn listar_por_id(pasta: &Path) -> std::io::Result<Vec<Entrada>> {
        let largo: Vec<u16> = pasta.as_os_str().encode_wide().chain(Some(0)).collect();
        let h = unsafe {
            CreateFileW(
                largo.as_ptr(),
                FILE_LIST_DIRECTORY,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                std::ptr::null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error());
        }
        let h = Handle(h);

        let mut saida = Vec::new();
        // Buffer de 64 KiB alinhado a 8 bytes.
        let mut buf = vec![0u64; 64 * 1024 / 8];
        let mut classe = FileIdBothDirectoryRestartInfo;
        loop {
            let ok = unsafe {
                GetFileInformationByHandleEx(
                    h.0,
                    classe,
                    buf.as_mut_ptr().cast(),
                    (buf.len() * 8) as u32,
                )
            };
            if ok == 0 {
                let erro = unsafe { GetLastError() };
                if erro == ERROR_NO_MORE_FILES {
                    break;
                }
                return Err(std::io::Error::from_raw_os_error(erro as i32));
            }
            classe = FileIdBothDirectoryInfo;
            let base = buf.as_ptr() as *const u8;
            let mut desloc = 0usize;
            loop {
                // SAFETY: o sistema preenche registros encadeados dentro do buffer.
                let info = unsafe { &*(base.add(desloc) as *const FILE_ID_BOTH_DIR_INFO) };
                let nome_ptr = unsafe { (info as *const FILE_ID_BOTH_DIR_INFO as *const u8).add(std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, FileName)) } as *const u16;
                let nome_len = info.FileNameLength as usize / 2;
                let nome = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(nome_ptr, nome_len) });
                let eh_pasta = info.FileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0;
                saida.push(Entrada {
                    nome,
                    eh_pasta,
                    // Para reparse points, EaSize guarda a tag de reparse.
                    link: tipo_link(info.FileAttributes, info.EaSize),
                    tamanho: info.EndOfFile.max(0) as u64,
                    em_disco: info.AllocationSize.max(0) as u64,
                    modificado_ms: filetime_para_ms(info.LastWriteTime),
                    id: if info.FileId != 0 { Some(info.FileId) } else { None },
                });
                if info.NextEntryOffset == 0 {
                    break;
                }
                desloc += info.NextEntryOffset as usize;
            }
        }
        Ok(saida)
    }

    /// Alternativa portátil: sem ID (sem deduplicação) e tamanho em disco = lógico.
    fn listar_std(pasta: &Path) -> std::io::Result<Vec<Entrada>> {
        use std::os::windows::fs::MetadataExt;
        let mut saida = Vec::new();
        for e in std::fs::read_dir(pasta)? {
            let Ok(e) = e else { continue };
            let Ok(m) = e.metadata() else { continue };
            let atributos = m.file_attributes();
            let link = if m.file_type().is_symlink() {
                Some(super::TipoLink::Simbolico)
            } else {
                None
            };
            saida.push(Entrada {
                nome: e.file_name().to_string_lossy().into_owned(),
                eh_pasta: atributos & FILE_ATTRIBUTE_DIRECTORY != 0,
                link,
                tamanho: m.len(),
                em_disco: m.len(),
                modificado_ms: filetime_para_ms(m.last_write_time() as i64),
                id: None,
            });
        }
        Ok(saida)
    }
}

#[cfg(not(windows))]
mod sistema {
    use super::Entrada;
    use std::path::Path;

    pub fn suprimir_dialogos() {}

    pub fn listar(pasta: &Path) -> std::io::Result<Vec<Entrada>> {
        let mut saida = Vec::new();
        for e in std::fs::read_dir(pasta)? {
            let Ok(e) = e else { continue };
            let Ok(m) = e.metadata() else { continue };
            saida.push(Entrada {
                nome: e.file_name().to_string_lossy().into_owned(),
                eh_pasta: m.is_dir(),
                link: if m.file_type().is_symlink() { Some(super::TipoLink::Simbolico) } else { None },
                tamanho: m.len(),
                em_disco: m.len(),
                modificado_ms: 0,
                id: None,
            });
        }
        Ok(saida)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::fs;
    use std::process::Command;

    fn sinais_nulos() -> (impl Fn() -> bool + Sync, impl Fn(u64, u64, u64, &str) + Sync) {
        (|| false, |_, _, _, _: &str| {})
    }

    fn rodar(p: &Path) -> Resultado {
        let (c, pr) = sinais_nulos();
        varrer(p, Opcoes { max_maiores: 500 }, &Sinais { cancelar: &c, progresso: &pr }).unwrap()
    }

    #[test]
    fn soma_arquivos_e_subpastas() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.bin"), vec![0u8; 1000]).unwrap();
        fs::create_dir_all(d.path().join("sub/sub2")).unwrap();
        fs::write(d.path().join("sub/b.bin"), vec![0u8; 2500]).unwrap();
        fs::write(d.path().join("sub/sub2/c.bin"), vec![0u8; 10]).unwrap();
        let r = rodar(d.path());
        assert_eq!(r.raiz.tamanho, 3510);
        assert_eq!(r.raiz.arquivos, 3);
        assert_eq!(r.raiz.pastas, 2);
        assert_eq!(r.raiz.arquivos_diretos, 1);
        assert_eq!(r.raiz.filhos[0].nome, "sub");
        assert_eq!(r.raiz.filhos[0].tamanho, 2510);
        assert!(r.raiz.em_disco >= r.raiz.tamanho, "em disco deve ser >= lógico");
        assert_eq!(r.maiores[0].tamanho, 2500);
        assert!(r.maiores[0].caminho.ends_with(r"sub\b.bin"));
        assert!(!r.maiores[0].caminho.starts_with(r"\\?\"));
    }

    #[test]
    fn hard_link_conta_uma_vez() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("original.bin"), vec![0u8; 4096]).unwrap();
        fs::hard_link(d.path().join("original.bin"), d.path().join("link.bin")).unwrap();
        let r = rodar(d.path());
        assert_eq!(r.raiz.tamanho, 4096);
        assert_eq!(r.raiz.arquivos, 1);
    }

    #[test]
    fn juncao_em_laco_nao_e_seguida() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir(d.path().join("pasta")).unwrap();
        fs::write(d.path().join("pasta/x.bin"), vec![0u8; 777]).unwrap();
        // Junção dentro de "pasta" apontando para a própria raiz (laço).
        let alvo = d.path().to_string_lossy().to_string();
        let juncao = d.path().join("pasta").join("volta").to_string_lossy().to_string();
        let st = Command::new("cmd").args(["/C", "mklink", "/J", &juncao, &alvo]).output().unwrap();
        assert!(st.status.success(), "mklink /J falhou: {st:?}");
        let r = rodar(d.path());
        assert_eq!(r.raiz.tamanho, 777);
        let pasta = &r.raiz.filhos[0];
        let volta = pasta.filhos.iter().find(|f| f.nome == "volta").unwrap();
        assert_eq!(volta.link, Some(TipoLink::Juncao));
        assert!(volta.filhos.is_empty());
    }

    #[test]
    fn caminho_longo_maior_que_260() {
        let d = tempfile::tempdir().unwrap();
        let mut p = caminho_estendido(d.path());
        for i in 0..12 {
            p.push(format!("pasta_com_nome_bem_comprido_{i:02}"));
        }
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("fundo.bin"), vec![0u8; 321]).unwrap();
        assert!(p.to_string_lossy().len() > 300);
        let r = rodar(d.path());
        assert_eq!(r.raiz.tamanho, 321);
        assert_eq!(r.raiz.pastas, 12);
    }

    #[test]
    fn cancelamento_interrompe() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir(d.path().join("a")).unwrap();
        let cancelar = || true;
        let pr = |_, _, _, _: &str| {};
        let r = varrer(d.path(), Opcoes { max_maiores: 0 }, &Sinais { cancelar: &cancelar, progresso: &pr });
        assert!(matches!(r, Err(ErroVarredura::Cancelada)));
    }

    #[test]
    fn raiz_inexistente_da_erro() {
        let (c, pr) = sinais_nulos();
        let r = varrer(Path::new(r"C:\nao\existe\kyro_teste"), Opcoes { max_maiores: 0 }, &Sinais { cancelar: &c, progresso: &pr });
        assert!(matches!(r, Err(ErroVarredura::RaizInvalida(_))));
    }

    #[test]
    fn converte_caminhos() {
        assert_eq!(caminho_estendido(Path::new(r"C:\x")), PathBuf::from(r"\\?\C:\x"));
        assert_eq!(caminho_estendido(Path::new(r"\\srv\share")), PathBuf::from(r"\\?\UNC\srv\share"));
        assert_eq!(caminho_exibicao(Path::new(r"\\?\UNC\srv\share")), r"\\srv\share");
        assert_eq!(caminho_exibicao(Path::new(r"\\?\C:\x")), r"C:\x");
    }

    #[test]
    fn remover_pasta_e_arquivo_atualiza_totais() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("a/b")).unwrap();
        fs::write(d.path().join("a/b/x.bin"), vec![0u8; 100]).unwrap();
        fs::write(d.path().join("a/y.bin"), vec![0u8; 50]).unwrap();
        fs::create_dir(d.path().join("c")).unwrap();
        fs::write(d.path().join("c/z.bin"), vec![0u8; 30]).unwrap();
        let mut r = rodar(d.path());
        assert_eq!((r.raiz.tamanho, r.raiz.arquivos, r.raiz.pastas), (180, 3, 3));

        // a = índice 0 (150 B), b = filho 0 de a.
        let b = remover_pasta(&mut r.raiz, &[0, 0]).unwrap();
        assert_eq!(b.nome, "b");
        assert_eq!((r.raiz.tamanho, r.raiz.arquivos, r.raiz.pastas), (80, 2, 2));
        assert_eq!(r.raiz.filhos[0].tamanho, 50);

        assert!(remover_arquivo(&mut r.raiz, &["c", "z.bin"], 30, 0));
        assert_eq!((r.raiz.tamanho, r.raiz.arquivos), (50, 1));
        assert!(!remover_arquivo(&mut r.raiz, &["nao", "existe.bin"], 1, 0));
    }

    /// Comparação manual com uma pasta real: `set KYRO_PASTA=...` e `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn pasta_real() {
        let p = std::env::var("KYRO_PASTA").expect("defina KYRO_PASTA");
        let t = std::time::Instant::now();
        let r = rodar(Path::new(&p));
        println!(
            "RESULTADO tamanho={} em_disco={} arquivos={} pastas={} sem_acesso={} segundos={:.2}",
            r.raiz.tamanho, r.raiz.em_disco, r.raiz.arquivos, r.raiz.pastas, r.sem_acesso, t.elapsed().as_secs_f64()
        );
    }
}
