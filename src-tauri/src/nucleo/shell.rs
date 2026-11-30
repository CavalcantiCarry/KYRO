//! Ações do Windows reutilizáveis por qualquer módulo: unidades, Lixeira,
//! exclusão permanente, abrir e propriedades.

use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
pub struct Unidade {
    /// Ex.: `D:\`
    pub raiz: String,
    /// Rótulo do volume (ex.: "HD 500GB"); vazio se não houver.
    pub rotulo: String,
    /// Ex.: "HD 500GB (D:)" ou "Disco Local (C:)".
    pub nome: String,
    pub sistema_arquivos: String,
    pub tipo: &'static str,
    pub total: u64,
    pub livre: u64,
}

#[tauri::command]
pub fn unidades_listar() -> Vec<Unidade> {
    imp::unidades()
}

/// Envia para a Lixeira (padrão) ou exclui permanentemente.
pub fn excluir(caminho: &Path, permanente: bool) -> Result<(), String> {
    if permanente {
        let estendido = crate::modulos::tamanho_pastas::varredura::caminho_estendido(caminho);
        let r = if estendido.is_dir() {
            std::fs::remove_dir_all(&estendido)
        } else {
            std::fs::remove_file(&estendido)
        };
        r.map_err(|e| format!("{}: {e}", caminho.display()))
    } else {
        imp::lixeira(caminho)
    }
}

#[tauri::command]
pub fn shell_abrir(caminho: String) -> Result<(), String> {
    imp::executar(&caminho, "open")
}

#[tauri::command]
pub fn shell_propriedades(caminho: String) -> Result<(), String> {
    imp::executar(&caminho, "properties")
}

#[cfg(windows)]
mod imp {
    use super::Unidade;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };
    use windows_sys::Win32::UI::Shell::{
        SHFileOperationW, ShellExecuteExW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI,
        FOF_SILENT, FO_DELETE, SHELLEXECUTEINFOW, SHFILEOPSTRUCTW,
    };
    /// Necessário para o verbo "properties" (não exportado pelo windows-sys 0.59).
    const SEE_MASK_INVALIDATEIDLIST: u32 = 0x0000_000C;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn largo(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn texto(buf: &[u16]) -> String {
        let fim = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..fim])
    }

    pub fn unidades() -> Vec<Unidade> {
        let mascara = unsafe { GetLogicalDrives() };
        let mut v = Vec::new();
        for i in 0..26u32 {
            if mascara & (1 << i) == 0 {
                continue;
            }
            let letra = (b'A' + i as u8) as char;
            let raiz = format!("{letra}:\\");
            let w = largo(&raiz);
            let tipo = match unsafe { GetDriveTypeW(w.as_ptr()) } {
                2 => "removivel",
                3 => "local",
                4 => "rede",
                5 => "cd",
                6 => "ram",
                _ => "outro",
            };
            let mut rotulo = [0u16; 261];
            let mut fs = [0u16; 261];
            let ok = unsafe {
                GetVolumeInformationW(
                    w.as_ptr(),
                    rotulo.as_mut_ptr(),
                    rotulo.len() as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    fs.as_mut_ptr(),
                    fs.len() as u32,
                )
            };
            if ok == 0 {
                // Unidade sem mídia (leitor de cartão vazio, CD) — ignora.
                continue;
            }
            let (mut total, mut livre) = (0u64, 0u64);
            unsafe {
                GetDiskFreeSpaceExW(w.as_ptr(), std::ptr::null_mut(), &mut total, &mut livre);
            }
            let rotulo = texto(&rotulo);
            let padrao = match tipo {
                "local" => "Disco Local",
                "removivel" => "Unidade removível",
                "rede" => "Unidade de rede",
                "cd" => "Unidade de CD",
                _ => "Unidade",
            };
            let nome = format!(
                "{} ({letra}:)",
                if rotulo.is_empty() { padrao } else { rotulo.as_str() }
            );
            v.push(Unidade {
                raiz,
                rotulo,
                nome,
                sistema_arquivos: texto(&fs),
                tipo,
                total,
                livre,
            });
        }
        v
    }

    pub fn lixeira(caminho: &Path) -> Result<(), String> {
        // pFrom precisa de lista terminada por dois zeros.
        let mut de: Vec<u16> = caminho.as_os_str().encode_wide().collect();
        de.extend([0, 0]);
        let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
        op.wFunc = FO_DELETE as _;
        op.pFrom = de.as_ptr();
        op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as _;
        let r = unsafe { SHFileOperationW(&mut op) };
        if r != 0 {
            return Err(format!("{}: falha ao enviar para a Lixeira (código {r:#x})", caminho.display()));
        }
        if op.fAnyOperationsAborted != 0 {
            return Err(format!("{}: operação cancelada", caminho.display()));
        }
        Ok(())
    }

    pub fn executar(caminho: &str, verbo: &str) -> Result<(), String> {
        let arquivo = largo(caminho);
        let verbo_w = largo(verbo);
        let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_INVALIDATEIDLIST;
        info.lpVerb = verbo_w.as_ptr();
        info.lpFile = arquivo.as_ptr();
        info.nShow = SW_SHOWNORMAL;
        if unsafe { ShellExecuteExW(&mut info) } == 0 {
            return Err(format!("{caminho}: {}", std::io::Error::last_os_error()));
        }
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod testes {
    use super::*;

    #[test]
    fn lista_unidade_c_com_nome() {
        let u = unidades_listar();
        let c = u.iter().find(|x| x.raiz == "C:\\").expect("C: deveria existir");
        assert!(c.nome.ends_with("(C:)"), "{}", c.nome);
        assert!(c.total > 0 && c.livre <= c.total);
        println!("{:?}", u.iter().map(|x| &x.nome).collect::<Vec<_>>());
    }

    #[test]
    fn exclusao_permanente_de_pasta_e_arquivo() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("p/q")).unwrap();
        std::fs::write(d.path().join("p/q/a.txt"), "x").unwrap();
        std::fs::write(d.path().join("b.txt"), "y").unwrap();
        excluir(&d.path().join("p"), true).unwrap();
        excluir(&d.path().join("b.txt"), true).unwrap();
        assert!(!d.path().join("p").exists());
        assert!(!d.path().join("b.txt").exists());
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Unidade;
    use std::path::Path;
    pub fn unidades() -> Vec<Unidade> {
        Vec::new()
    }
    pub fn lixeira(_: &Path) -> Result<(), String> {
        Err("Lixeira não suportada neste sistema".into())
    }
    pub fn executar(_: &str, _: &str) -> Result<(), String> {
        Err("não suportado".into())
    }
}
