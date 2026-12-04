//! «Claude и ChatGPT только через VPN» — галка в настройках.
//!
//! Anthropic и OpenAI блокируют аккаунты, в которые заходили из
//! неподдерживаемых стран. Чаще всего это случайность: VPN отвалился после
//! сна или ещё не подключился, а Claude Code или ChatGPT уже стучатся в сеть
//! с настоящего адреса. Галка закрывает им дорогу в обход туннеля — даже
//! когда CryVPN закрыт. Остальной интернет не трогаем.
//!
//! Windows — это служба CryVPN Guard AI (github.com/CryAdmin/CryGUARD,
//! MIT): она едет внутри установщика как `resources\cryguard-ctl.exe`.
//! Служба работает от SYSTEM, а CryVPN стоит в папке пользователя, куда
//! пишет кто угодно, — запускать службу оттуда значило бы отдать SYSTEM
//! любой программе. Поэтому при включении копируем её в Program Files.
//! Стоит отдельная программа CryVPN Guard AI — пользуемся её службой и
//! её не трогаем: защита одна и та же.
//!
//! Linux — таблица `inet cryvpn_guard` в nftables: адреса ИИ закрыты на
//! настоящих сетевых картах (ethernet, Wi-Fi, ppp), туннели не трогаем.
//! Правила ставит сценарий `/usr/lib/CryVPN/cryvpn-guard` (root через
//! pkexec, без пароля — см. polkit), они же грузятся при загрузке службой
//! systemd. Адреса ChatGPT и Copilot меняются — пока приложение работает,
//! освежаем их раз в несколько минут.

use serde::Serialize;

#[derive(Serialize, Clone, Copy)]
pub struct Состояние {
    /// Есть ли эта защита здесь вообще (Linux из AppImage — нет).
    pub доступно: bool,
    pub включено: bool,
}

#[cfg(windows)]
pub use windows::*;

#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(not(any(windows, target_os = "linux")))]
pub fn состояние() -> Состояние {
    Состояние { доступно: false, включено: false }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn поменять(_включить: bool) -> Result<(), String> {
    Err("Эта защита есть только на Windows и Linux".into())
}

/// Запомнить выбор: по нему защиту возвращают, если её снесли (Windows).
#[cfg(any(windows, target_os = "linux"))]
fn запомнить(включить: bool) {
    let mut н = crate::settings::прочитать();
    if н.ии_через_vpn != включить {
        н.ии_через_vpn = включить;
        let _ = crate::settings::сохранить_как_есть(&н);
    }
}

// ─────────────────────────────── Windows ───────────────────────────────

#[cfg(windows)]
mod windows {
    use super::{запомнить, Состояние};
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::Duration;

    const БЕЗ_ОКНА: u32 = 0x0800_0000;
    const СЛУЖБА: &str = "CryGUARD";

    /// Копия, которая едет в установщике (папка пользователя).
    fn в_установке() -> Option<PathBuf> {
        let п = std::env::current_exe().ok()?.parent()?.join(r"resources\cryguard-ctl.exe");
        п.is_file().then_some(п)
    }

    /// Куда кладём службу: писать туда может только администратор.
    fn папка_службы() -> PathBuf {
        let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        Path::new(&pf).join("CryVPN Guard")
    }

    fn наша_служба() -> PathBuf {
        папка_службы().join("cryguard-ctl.exe")
    }

    /// Путь к программе службы из реестра; `None` — службы нет.
    fn путь_службы() -> Option<String> {
        use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ};
        let ключ: Vec<u16> = format!(r"SYSTEM\CurrentControlSet\Services\{СЛУЖБА}").encode_utf16().chain([0]).collect();
        let имя: Vec<u16> = "ImagePath".encode_utf16().chain([0]).collect();
        let mut буфер = vec![0u16; 1024];
        let mut размер = (буфер.len() * 2) as u32;
        // SAFETY: строки с нулём на конце, буфер наш и размер указан в байтах.
        let код = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                ключ.as_ptr(),
                имя.as_ptr(),
                RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | 0x1000_0000, // RRF_NOEXPAND
                std::ptr::null_mut(),
                буфер.as_mut_ptr().cast(),
                &mut размер,
            )
        };
        if код != 0 {
            return None;
        }
        let длина = (размер as usize / 2).saturating_sub(1);
        Some(String::from_utf16_lossy(&буфер[..длина.min(буфер.len())]))
    }

    fn служба_наша(путь: &str) -> bool {
        путь.to_lowercase().contains(&наша_служба().display().to_string().to_lowercase())
    }

    fn ctl(программа: &Path, доводы: &[&str]) -> Result<String, String> {
        let вывод = Command::new(программа)
            .args(доводы)
            .creation_flags(БЕЗ_ОКНА)
            .output()
            .map_err(|e| format!("служба защиты не запустилась: {e}"))?;
        let текст = String::from_utf8_lossy(&вывод.stdout).trim().to_string();
        if вывод.status.success() {
            Ok(текст)
        } else {
            let ошибка = String::from_utf8_lossy(&вывод.stderr).trim().to_string();
            Err(if ошибка.is_empty() { текст } else { ошибка })
        }
    }

    fn sc(доводы: &[&str]) -> bool {
        Command::new("sc.exe").args(доводы).creation_flags(БЕЗ_ОКНА).output().is_ok_and(|в| в.status.success())
    }

    /// Положить службу в Program Files. Если она там уже работает —
    /// остановить на время замены: правила при этом остаются на месте.
    fn разложить() -> Result<PathBuf, String> {
        let исходник = в_установке().ok_or("В установке нет службы защиты — переустановите CryVPN")?;
        let цель = наша_служба();
        let новое = std::fs::read(&исходник).map_err(|e| format!("служба защиты: {e}"))?;
        if std::fs::read(&цель).is_ok_and(|старое| старое == новое) {
            return Ok(цель);
        }
        std::fs::create_dir_all(папка_службы()).map_err(|e| format!("папка службы: {e}"))?;
        let работала = путь_службы().is_some_and(|п| служба_наша(&п));
        if работала {
            sc(&["stop", СЛУЖБА]);
        }
        let mut итог = Ok(());
        for _ in 0..20 {
            итог = std::fs::write(&цель, &новое);
            if итог.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        if работала {
            sc(&["start", СЛУЖБА]);
        }
        итог.map_err(|e| format!("не удалось положить службу защиты: {e}"))?;
        Ok(цель)
    }

    pub fn состояние() -> Состояние {
        let доступно = в_установке().is_some();
        let включено = путь_службы().is_some()
            && в_установке().is_some_and(|п| ctl(&п, &["status"]).is_ok_and(|о| о == "on"));
        Состояние { доступно, включено }
    }

    pub fn поменять(включить: bool) -> Result<(), String> {
        let ctl_рядом = в_установке().ok_or("В установке нет службы защиты — переустановите CryVPN")?;
        if включить {
            if путь_службы().is_none() {
                // Своей службы и отдельной программы нет — ставим свою.
                let служба = разложить()?;
                ctl(&служба, &["install", "--on"])?;
            }
            // Служба уже была (своя или отдельной программы) — просто включаем.
            ctl(&ctl_рядом, &["on"]).map_err(|e| format!("Не вышло включить защиту: {e}"))?;
        } else if путь_службы().is_some() {
            ctl(&ctl_рядом, &["off"]).map_err(|e| format!("Не вышло выключить защиту: {e}"))?;
        }
        запомнить(включить);
        Ok(())
    }

    /// При запуске: обновить свою службу вместе с CryVPN, вернуть её, если
    /// галка стоит, а службы нет (удалили отдельную программу, CryVPN
    /// переставили), и убрать свою копию, если службу забрала отдельная
    /// программа CryVPN Guard AI.
    pub fn привести_в_порядок() {
        match путь_службы() {
            Some(п) if служба_наша(&п) => {
                let _ = разложить();
            }
            Some(_) => {
                let _ = std::fs::remove_dir_all(папка_службы());
            }
            None => {
                if crate::settings::прочитать().ии_через_vpn {
                    let _ = поменять(true);
                }
            }
        }
    }
}

// ──────────────────────────────── Linux ────────────────────────────────

#[cfg(target_os = "linux")]
mod linux {
    use super::{запомнить, Состояние};
    use std::collections::BTreeSet;
    use std::net::IpAddr;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::Duration;

    const ПОМОЩНИК: &str = "/usr/lib/CryVPN/cryvpn-guard";
    /// Есть файл — защита включена (его же грузит systemd при загрузке).
    const ПРАВИЛА: &str = "/etc/CryVPN/guard.nft";
    /// Больше стольких накопленных адресов — собираем заново.
    const ПРЕДЕЛ: usize = 1500;

    fn накопленные_файл() -> Option<PathBuf> {
        Some(crate::paths::папка_данных()?.join("guard-ips.txt"))
    }

    fn накопленные() -> BTreeSet<IpAddr> {
        накопленные_файл()
            .and_then(|ф| std::fs::read_to_string(ф).ok())
            .map(|т| т.lines().filter_map(|с| с.trim().parse().ok()).collect())
            .unwrap_or_default()
    }

    fn помощник(доводы: &[String]) -> Result<(), String> {
        let вывод = Command::new("pkexec")
            .arg(ПОМОЩНИК)
            .args(доводы)
            .stdin(Stdio::null())
            .output()
            .map_err(|_| "Не найден pkexec — установите пакет polkit".to_string())?;
        if вывод.status.success() {
            return Ok(());
        }
        Err(match вывод.status.code() {
            Some(126) | Some(127) => "Система не дала прав на защиту".into(),
            Some(4) => "Не найден nft — установите пакет nftables".into(),
            _ => format!("Защита не применилась: {}", String::from_utf8_lossy(&вывод.stderr).trim()),
        })
    }

    fn поставить(адреса: &BTreeSet<IpAddr>) -> Result<(), String> {
        let mut доводы = vec!["on".to_string()];
        доводы.extend(адреса.iter().map(|а| а.to_string()));
        помощник(&доводы)
    }

    pub fn состояние() -> Состояние {
        Состояние { доступно: Path::new(ПОМОЩНИК).is_file(), включено: Path::new(ПРАВИЛА).is_file() }
    }

    pub fn поменять(включить: bool) -> Result<(), String> {
        if !Path::new(ПОМОЩНИК).is_file() {
            return Err("Эта защита есть в CryVPN из пакета .deb или .rpm".into());
        }
        if включить {
            let mut адреса = накопленные();
            адреса.extend(днс::найти(&super::ИМЕНА, Duration::from_secs(3)));
            поставить(&адреса)?;
            сохранить(&адреса);
        } else {
            помощник(&["off".to_string()])?;
        }
        запомнить(включить);
        Ok(())
    }

    fn сохранить(адреса: &BTreeSet<IpAddr>) {
        if let Some(ф) = накопленные_файл() {
            let текст: String = адреса.iter().map(|а| format!("{а}\n")).collect();
            let _ = std::fs::write(ф, текст);
        }
    }

    /// Пока приложение работает: нашлись новые адреса — переставить правила.
    pub fn освежить() {
        if !состояние().включено {
            return;
        }
        let свежие: BTreeSet<IpAddr> = днс::найти(&super::ИМЕНА, Duration::from_secs(3)).into_iter().collect();
        if свежие.is_empty() {
            return;
        }
        let mut адреса = накопленные();
        if свежие.is_subset(&адреса) {
            return;
        }
        if адреса.len() + свежие.len() > ПРЕДЕЛ {
            адреса.clear();
        }
        адреса.extend(свежие);
        if поставить(&адреса).is_ok() {
            сохранить(&адреса);
        }
    }

    pub mod днс {
        //! Адреса имён у 1.1.1.1 и 8.8.8.8 напрямую (UDP), A и AAAA.
        //! Системный DNS под VPN часто отдаёт подставные адреса (198.18.x,
        //! 240.x) — нам нужны настоящие, куда программа пойдёт без VPN.
        use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
        use std::time::{Duration, Instant};

        const СЕРВЕРЫ: [Ipv4Addr; 2] = [Ipv4Addr::new(1, 1, 1, 1), Ipv4Addr::new(8, 8, 8, 8)];
        const A: u16 = 1;
        const AAAA: u16 = 28;

        pub fn найти(имена: &[&str], срок: Duration) -> Vec<IpAddr> {
            let Ok(гнездо) = UdpSocket::bind("0.0.0.0:0") else { return Vec::new() };
            let mut вопросы = Vec::new();
            for имя in имена {
                for т in [A, AAAA] {
                    if let Some(в) = вопрос(вопросы.len() as u16, имя, т) {
                        вопросы.push(в);
                    }
                }
            }
            let mut отправлено = 0;
            for с in СЕРВЕРЫ {
                for в in &вопросы {
                    if гнездо.send_to(в, (с, 53)).is_ok() {
                        отправлено += 1;
                    }
                }
            }
            let конец = Instant::now() + срок;
            let mut итог = Vec::new();
            let mut получено = 0;
            let mut буфер = [0u8; 1500];
            while получено < отправлено {
                let осталось = конец.saturating_duration_since(Instant::now());
                if осталось.is_zero() || гнездо.set_read_timeout(Some(осталось)).is_err() {
                    break;
                }
                let Ok((n, откуда)) = гнездо.recv_from(&mut буфер) else { break };
                if !matches!(откуда, SocketAddr::V4(а) if а.port() == 53 && СЕРВЕРЫ.contains(а.ip())) {
                    continue;
                }
                let Some((номер, адреса)) = ответ(&буфер[..n]) else { continue };
                if номер as usize >= вопросы.len() {
                    continue;
                }
                получено += 1;
                итог.extend(адреса.into_iter().filter(настоящий));
            }
            итог.sort();
            итог.dedup();
            итог
        }

        fn вопрос(номер: u16, имя: &str, тип: u16) -> Option<Vec<u8>> {
            let mut в = Vec::with_capacity(32 + имя.len());
            в.extend_from_slice(&номер.to_be_bytes());
            в.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]);
            for метка in имя.trim_end_matches('.').split('.') {
                if метка.is_empty() || метка.len() > 63 || !метка.is_ascii() {
                    return None;
                }
                в.push(метка.len() as u8);
                в.extend_from_slice(метка.as_bytes());
            }
            в.push(0);
            в.extend_from_slice(&тип.to_be_bytes());
            в.extend_from_slice(&[0, 1]);
            Some(в)
        }

        fn ответ(б: &[u8]) -> Option<(u16, Vec<IpAddr>)> {
            if б.len() < 12 || б[2] & 0x80 == 0 {
                return None;
            }
            let номер = u16::from_be_bytes([б[0], б[1]]);
            let вопросов = u16::from_be_bytes([б[4], б[5]]);
            let ответов = u16::from_be_bytes([б[6], б[7]]);
            let mut п = 12;
            for _ in 0..вопросов {
                п = пропустить_имя(б, п)? + 4;
            }
            let mut адреса = Vec::new();
            for _ in 0..ответов {
                п = пропустить_имя(б, п)?;
                let з = б.get(п..п + 10)?;
                let тип = u16::from_be_bytes([з[0], з[1]]);
                let длина = u16::from_be_bytes([з[8], з[9]]) as usize;
                п += 10;
                let д = б.get(п..п + длина)?;
                match (тип, длина) {
                    (A, 4) => адреса.push(IpAddr::V4(Ipv4Addr::new(д[0], д[1], д[2], д[3]))),
                    (AAAA, 16) => {
                        let mut а = [0u8; 16];
                        а.copy_from_slice(д);
                        адреса.push(IpAddr::V6(Ipv6Addr::from(а)));
                    }
                    _ => {}
                }
                п += длина;
            }
            Some((номер, адреса))
        }

        fn пропустить_имя(б: &[u8], mut п: usize) -> Option<usize> {
            loop {
                let длина = *б.get(п)? as usize;
                if длина & 0xC0 == 0xC0 {
                    return Some(п + 2);
                }
                if длина == 0 {
                    return Some(п + 1);
                }
                п += 1 + длина;
            }
        }

        /// Только настоящие адреса в интернете: без частных, служебных и
        /// подставных (198.18/15 и 240/4 раздают VPN-клиенты под fake-ip).
        pub fn настоящий(ip: &IpAddr) -> bool {
            match ip {
                IpAddr::V4(а) => {
                    let [x, y, ..] = а.octets();
                    !(а.is_private()
                        || а.is_loopback()
                        || а.is_link_local()
                        || а.is_multicast()
                        || а.is_broadcast()
                        || а.is_unspecified()
                        || x == 0
                        || x >= 240
                        || (x == 198 && (y & 0xFE) == 18)
                        || (x == 100 && (y & 0xC0) == 64))
                }
                IpAddr::V6(а) => а.segments()[0] & 0xE000 == 0x2000,
            }
        }

        #[cfg(test)]
        mod tests {
            use super::*;

            #[test]
            fn разбор_ответа() {
                let mut пакет = vec![0, 7, 0x81, 0x80, 0, 1, 0, 2, 0, 0, 0, 0];
                пакет.extend_from_slice(b"\x06claude\x02ai\x00\x00\x01\x00\x01");
                пакет.extend_from_slice(&[0xC0, 12, 0, 5, 0, 1, 0, 0, 0, 60, 0, 4, 1, b'x', 0xC0, 12]);
                пакет.extend_from_slice(&[0xC0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 160, 79, 104, 10]);
                let (номер, адреса) = ответ(&пакет).unwrap();
                assert_eq!(номер, 7);
                assert_eq!(адреса, vec!["160.79.104.10".parse::<IpAddr>().unwrap()]);
                assert!(ответ(&пакет[..пакет.len() - 3]).is_none());
                assert!(ответ(&вопрос(1, "a.b", A).unwrap()).is_none());
            }

            #[test]
            fn подставные_отбрасываем() {
                for плохой in ["198.18.0.5", "240.0.0.1", "10.1.1.1", "127.0.0.1", "100.100.1.1", "fd00::1", "::1"] {
                    assert!(!настоящий(&плохой.parse().unwrap()), "{плохой}");
                }
                for хороший in ["160.79.104.10", "104.18.32.47", "2606:4700::6810:202f"] {
                    assert!(настоящий(&хороший.parse().unwrap()), "{хороший}");
                }
            }
        }
    }
}

/// Имена сервисов ИИ — те же, что у CryVPN Guard AI (CryGUARD, src/ai.rs).
/// Сети Anthropic зашиты в сценарии Linux, их узнавать не нужно.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const ИМЕНА: [&str; 21] = [
    "claude.ai",
    "claude.com",
    "api.anthropic.com",
    "anthropic.com",
    "console.anthropic.com",
    "platform.claude.com",
    "statsig.anthropic.com",
    "mcp-proxy.anthropic.com",
    "api.openai.com",
    "openai.com",
    "chatgpt.com",
    "chat.openai.com",
    "auth.openai.com",
    "auth0.openai.com",
    "ab.chatgpt.com",
    "ws.chatgpt.com",
    "cdn.oaistatic.com",
    "files.oaiusercontent.com",
    "api.githubcopilot.com",
    "api.individual.githubcopilot.com",
    "copilot-proxy.githubusercontent.com",
];
