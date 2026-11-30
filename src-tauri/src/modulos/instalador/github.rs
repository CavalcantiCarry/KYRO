//! Fonte "GitHub": apps que não estão no winget, instalados a partir da release
//! oficial do próprio projeto. O arquivo é baixado da release mais recente e só é
//! executado se o SHA-256 bater com o publicado pelo GitHub para aquele arquivo.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Release {
    pub tag: String,
    pub url: String,
    pub nome_arquivo: String,
    pub tamanho: u64,
    /// SHA-256 em hexadecimal minúsculo, publicado pelo GitHub.
    pub sha256: String,
}

#[derive(Deserialize)]
struct ReleaseApi {
    tag_name: String,
    assets: Vec<AssetApi>,
}

#[derive(Deserialize)]
struct AssetApi {
    name: String,
    size: u64,
    browser_download_url: String,
    digest: Option<String>,
}

fn agente() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .user_agent("KYRO-instalador")
        .build()
}

/// Última release publicada do repositório, com o arquivo `arquivo`.
pub fn ultima_release(repo: &str, arquivo: &str) -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let r: ReleaseApi = agente()
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("GitHub indisponível ({repo}): {e}"))?
        .into_json()
        .map_err(|e| format!("Resposta inválida do GitHub: {e}"))?;
    let a = r
        .assets
        .into_iter()
        .find(|a| a.name.eq_ignore_ascii_case(arquivo))
        .ok_or_else(|| format!("A release {} não tem o arquivo {arquivo}", r.tag_name))?;
    let sha256 = a
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(str::to_lowercase)
        .ok_or_else(|| format!("O GitHub não publicou o SHA-256 de {arquivo}; instalação recusada por segurança"))?;
    Ok(Release { tag: r.tag_name, url: a.browser_download_url, nome_arquivo: a.name, tamanho: a.size, sha256 })
}

/// Baixa para a pasta temporária conferindo o SHA-256. `progresso(baixado, total)`;
/// `cancelar()` interrompe. Em erro ou cancelamento o arquivo parcial é apagado.
pub fn baixar(
    rel: &Release,
    progresso: &dyn Fn(u64, u64),
    cancelar: &dyn Fn() -> bool,
) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join("kyro-instalador");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let destino = dir.join(&rel.nome_arquivo);
    let r = baixar_em(rel, &destino, progresso, cancelar);
    if r.is_err() {
        let _ = std::fs::remove_file(&destino);
    }
    r.map(|_| destino)
}

fn baixar_em(rel: &Release, destino: &Path, progresso: &dyn Fn(u64, u64), cancelar: &dyn Fn() -> bool) -> Result<(), String> {
    let resp = agente().get(&rel.url).call().map_err(|e| format!("Falha ao baixar: {e}"))?;
    let mut leitor = resp.into_reader();
    let mut arquivo = std::fs::File::create(destino).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut total = 0u64;
    loop {
        if cancelar() {
            return Err("cancelado".into());
        }
        let n = leitor.read(&mut buf).map_err(|e| format!("Falha ao baixar: {e}"))?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        arquivo.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        total += n as u64;
        progresso(total, rel.tamanho);
    }
    arquivo.flush().map_err(|e| e.to_string())?;
    let obtido = hex(&hash.finalize());
    if obtido != rel.sha256 {
        return Err(format!("SHA-256 não confere (esperado {}, obtido {obtido}); arquivo descartado", rel.sha256));
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// O app aparece em "Programas e Recursos"? (procura a chave de desinstalação)
pub fn instalado(chave_desinstalacao: &str) -> bool {
    imp::chave_existe(&format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{chave_desinstalacao}"))
}

/// Executa o instalador e espera terminar. Se ele exigir administrador, pede a elevação (UAC).
pub fn executar_instalador(caminho: &Path, args: &[&str]) -> Result<i32, String> {
    imp::executar(caminho, args)
}

#[cfg(windows)]
mod imp {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY,
        KEY_WOW64_64KEY,
    };
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;
    const ERROR_ELEVATION_REQUIRED: i32 = 740;

    fn largo(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    pub fn chave_existe(caminho: &str) -> bool {
        let c = largo(caminho);
        let tentativas: [(HKEY, u32); 4] = [
            (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
            (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
            (HKEY_CURRENT_USER, KEY_WOW64_64KEY),
            (HKEY_CURRENT_USER, KEY_WOW64_32KEY),
        ];
        tentativas.iter().any(|&(raiz, visao)| {
            let mut h: HKEY = std::ptr::null_mut();
            let r = unsafe { RegOpenKeyExW(raiz, c.as_ptr(), 0, KEY_READ | visao, &mut h) };
            if r == ERROR_SUCCESS {
                unsafe { RegCloseKey(h) };
                true
            } else {
                false
            }
        })
    }

    pub fn executar(caminho: &Path, args: &[&str]) -> Result<i32, String> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        match std::process::Command::new(caminho).args(args).creation_flags(CREATE_NO_WINDOW).status() {
            Ok(s) => Ok(s.code().unwrap_or(-1)),
            Err(e) if e.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED) => executar_elevado(caminho, args),
            Err(e) => Err(format!("Não foi possível executar o instalador: {e}")),
        }
    }

    fn executar_elevado(caminho: &Path, args: &[&str]) -> Result<i32, String> {
        let arquivo: Vec<u16> = caminho.as_os_str().encode_wide().chain(Some(0)).collect();
        let params = largo(&args.join(" "));
        let verbo = largo("runas");
        let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verbo.as_ptr();
        info.lpFile = arquivo.as_ptr();
        info.lpParameters = params.as_ptr();
        info.nShow = SW_HIDE;
        if unsafe { ShellExecuteExW(&mut info) } == 0 {
            return Err(format!("Permissão de administrador negada ou falha: {}", std::io::Error::last_os_error()));
        }
        let mut codigo: u32 = 0;
        unsafe {
            WaitForSingleObject(info.hProcess, INFINITE);
            GetExitCodeProcess(info.hProcess, &mut codigo);
            CloseHandle(info.hProcess);
        }
        Ok(codigo as i32)
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;
    pub fn chave_existe(_: &str) -> bool {
        false
    }
    pub fn executar(_: &Path, _: &[&str]) -> Result<i32, String> {
        Err("não suportado".into())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn hex_minusculo() {
        assert_eq!(hex(&[0x0a, 0xff, 0x10]), "0aff10");
    }

    #[test]
    fn chave_inexistente() {
        assert!(!instalado("{00000000-0000-0000-0000-000000000000}_kyro_teste"));
    }

    /// Consulta a release real do Blur: `cargo test release_do_blur -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn release_do_blur() {
        let r = ultima_release("f0e/blur", "blur-Windows-Installer-x64.exe").unwrap();
        println!("RELEASE {} {} bytes sha256={}", r.tag, r.tamanho, r.sha256);
        assert_eq!(r.sha256.len(), 64);
    }

    /// Baixa um arquivo pequeno real (1 MB) e confere o SHA-256; não executa nada.
    /// `cargo test baixa_e_confere_hash -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn baixa_e_confere_hash() {
        let r = ultima_release("f0e/blur", "blur-cli-macOS-Release-arm64.tar.gz").unwrap();
        let p = baixar(&r, &|_, _| {}, &|| false).unwrap();
        println!("BAIXADO {} ({} bytes) hash ok", p.display(), std::fs::metadata(&p).unwrap().len());
        std::fs::remove_file(&p).unwrap();

        // Hash adulterado → recusa e apaga o arquivo.
        let mut ruim = r.clone();
        ruim.sha256 = "0".repeat(64);
        let e = baixar(&ruim, &|_, _| {}, &|| false).unwrap_err();
        assert!(e.contains("SHA-256 não confere"), "{e}");
        assert!(!std::env::temp_dir().join("kyro-instalador").join(&r.nome_arquivo).exists());
    }
}
