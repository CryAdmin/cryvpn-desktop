//! Настройки приложения: что помнить между запусками.
//!
//! Лежат простым файлом рядом с данными приложения. Секретов здесь нет —
//! только то, как человек хочет, чтобы программа себя вела.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
// Поля, которых нет в старом файле настроек, берутся по умолчанию. Без
// этого первое же новое поле обнуляло человеку все прежние настройки.
#[serde(default)]
pub struct Настройки {
    /// Запускать вместе с Windows. Делается заданием планировщика, а не
    /// записью в автозагрузку: приложению нужны права администратора, а
    /// обычная автозагрузка с ними показывает окно согласия при каждом
    /// входе в систему — или просто молча не запускается.
    pub с_виндой: bool,
    /// Подключаться самому, без кнопки. На компьютере — при каждом запуске
    /// приложения (вместе с «Запускать вместе с Windows» это и есть «VPN
    /// включается с компьютером»), на Android — при включении телефона.
    pub сразу_подключаться: bool,
    pub свёрнутым: bool,
    /// Крестик сворачивает приложение в значок возле часов, VPN при этом
    /// продолжает работать. Включено по умолчанию: человек, закрывший
    /// окно, не ждёт, что вместе с ним пропадёт защита.
    pub в_трее: bool,
    /// Последний выбранный сервер — чтобы не искать его заново.
    pub последний_сервер: Option<usize>,
    /// Программы, чей трафик идёт мимо VPN. На компьютере `путь` — это
    /// полный путь к файлу программы, на Android — имя её пакета.
    pub мимо_vpn: Vec<crate::apps::Программа>,
    /// Каким DNS пользуется туннель. Пусто — по умолчанию, `google` и
    /// `adguard` — готовые варианты, иначе — адреса, записанные человеком.
    /// Настройки DNS самой системы приложение не трогает: выбор действует
    /// только внутри туннеля и только пока он поднят.
    pub днс: String,
    /// Защита от утечки (kill switch): если VPN оборвался, интернет не
    /// работает напрямую, а ждёт, пока VPN поднимется снова. Выключена по
    /// умолчанию — включает тот, кому это нужно.
    pub защита: bool,
    /// «Claude и ChatGPT только через VPN» (Windows и Linux). Само
    /// состояние живёт в системе (служба, nftables) — здесь только выбор
    /// человека, по нему защиту возвращают, если её снесли. Меняется
    /// только командой защиты (guard.rs), не общим сохранением настроек.
    pub ии_через_vpn: bool,
}

impl Default for Настройки {
    fn default() -> Self {
        Self {
            с_виндой: false,
            сразу_подключаться: false,
            свёрнутым: false,
            в_трее: true,
            последний_сервер: None,
            мимо_vpn: Vec::new(),
            днс: String::new(),
            защита: false,
            ии_через_vpn: false,
        }
    }
}

fn путь() -> Option<PathBuf> {
    Some(crate::paths::папка_данных()?.join("settings.json"))
}

pub fn прочитать() -> Настройки {
    let Some(п) = путь() else {
        return Настройки::default();
    };
    std::fs::read_to_string(п)
        .ok()
        .and_then(|т| serde_json::from_str(&т).ok())
        .unwrap_or_default()
}

/// DNS по умолчанию: Cloudflare, запасным — Google.
const ДНС_ПО_УМОЛЧАНИЮ: [&str; 2] = ["1.1.1.1", "8.8.8.8"];

/// Адреса, записанные человеком: один или два адреса IPv4 через запятую
/// или пробел. Что-то иное — `None`.
fn свои_адреса(запись: &str) -> Option<Vec<String>> {
    let части: Vec<&str> =
        запись.split([',', ';', ' ']).map(str::trim).filter(|ч| !ч.is_empty()).collect();
    if части.is_empty() || части.len() > 2 {
        return None;
    }
    части
        .into_iter()
        .map(|ч| ч.parse::<std::net::Ipv4Addr>().ok().map(|а| а.to_string()))
        .collect()
}

/// Адреса DNS для туннеля по выбору из настроек. Непонятный выбор
/// молча превращается в «по умолчанию»: без DNS туннель бесполезен.
pub fn адреса_днс(выбор: &str) -> Vec<String> {
    let готовые: &[&str] = match выбор.trim() {
        "" => &ДНС_ПО_УМОЛЧАНИЮ,
        "google" => &["8.8.8.8", "8.8.4.4"],
        "adguard" => &["94.140.14.14", "94.140.15.15"],
        свой => return свои_адреса(свой)
            .unwrap_or_else(|| ДНС_ПО_УМОЛЧАНИЮ.iter().map(|а| а.to_string()).collect()),
    };
    готовые.iter().map(|а| а.to_string()).collect()
}

pub fn записать(новые: &Настройки) -> Result<(), String> {
    // Свой DNS проверяем до записи: с опечаткой в адресе у человека
    // перестали бы открываться сайты, и виноват оказался бы VPN.
    let днс = новые.днс.trim();
    if !matches!(днс, "" | "google" | "adguard") && свои_адреса(днс).is_none() {
        return Err("Адрес DNS записан неверно. Нужен адрес вида 8.8.8.8, можно два через запятую".into());
    }

    // Автозапуск — это не запись в файле, а состояние системы.
    // Приводим его в соответствие здесь же, чтобы галка и реальность
    // не разъехались.
    автозапуск(новые.с_виндой)?;
    #[cfg(target_os = "android")]
    crate::android::подключаться_при_включении(новые.сразу_подключаться)?;

    // Выбор защиты ИИ меняет только её команда: окно настроек прислало бы
    // то, что прочитало при открытии, и затёрло бы свежий выбор.
    let mut новые = новые.clone();
    новые.ии_через_vpn = прочитать().ии_через_vpn;
    сохранить_как_есть(&новые)
}

/// Записать файл настроек без побочных действий.
pub fn сохранить_как_есть(новые: &Настройки) -> Result<(), String> {
    let п = путь().ok_or("не найдена папка настроек")?;
    let текст = serde_json::to_string_pretty(новые).map_err(|e| e.to_string())?;
    std::fs::write(п, текст).map_err(|e| e.to_string())
}

/// Галка «Запускать вместе с Windows» стоит, а задания нет — ставим снова.
#[cfg(windows)]
pub fn вернуть_автозапуск() {
    use std::os::windows::process::CommandExt;
    if !прочитать().с_виндой {
        return;
    }
    let есть = std::process::Command::new("schtasks")
        .args(["/query", "/tn", "CryVPNAutostart"])
        .creation_flags(0x08000000)
        .output()
        .is_ok_and(|в| в.status.success());
    if !есть {
        let _ = автозапуск(true);
    }
}

/// Задание планировщика с повышенными правами: только так приложение,
/// которому нужны права администратора, стартует при входе без окна
/// согласия.
#[cfg(windows)]
fn автозапуск(включить: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const БЕЗ_ОКНА: u32 = 0x08000000;
    // Имя задания только латиницей и вызов без посредника cmd: с русским
    // именем командная строка Windows коверкала его кодировкой, и галка
    // в настройках кончалась ошибкой.
    const ИМЯ: &str = "CryVPNAutostart";

    let mut команда = std::process::Command::new("schtasks");
    if включить {
        let путь = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .display()
            .to_string();
        команда.args([
            "/create",
            "/tn",
            ИМЯ,
            "/tr",
            &format!("\"{путь}\""),
            "/sc",
            "onlogon",
            "/rl",
            "HIGHEST",
            "/f",
        ]);
    } else {
        команда.args(["/delete", "/tn", ИМЯ, "/f"]);
    }

    let вывод = команда
        .creation_flags(БЕЗ_ОКНА)
        .output()
        .map_err(|e| format!("не удалось изменить автозапуск: {e}"))?;

    // Задание, созданное так, по умолчанию не стартует от батареи,
    // снимается при переходе на батарею и живёт не дольше трёх суток. На
    // ноутбуке это значило: выдернул зарядку — планировщик убил приложение
    // вместе с VPN, молча. Снимаем все три ограничения. Не вышло —
    // автозапуск всё равно есть, просто с прежними оговорками.
    if включить && вывод.status.success() {
        let скрипт = format!(
            "$s = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero); Set-ScheduledTask -TaskName '{ИМЯ}' -Settings $s | Out-Null"
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &скрипт])
            .creation_flags(БЕЗ_ОКНА)
            .output();
    }

    // Удаление несуществующего задания — не ошибка: человек мог выключить
    // галку, которая и так была выключена.
    if вывод.status.success() || !включить {
        Ok(())
    } else {
        Err("Windows не дала настроить автозапуск. Запустите приложение от имени администратора".into())
    }
}

/// macOS: агент запуска в папке пользователя. Система сама поднимает
/// приложение при входе; прав администратора для этого не нужно.
#[cfg(target_os = "macos")]
fn автозапуск(включить: bool) -> Result<(), String> {
    let дом = std::env::var("HOME").map_err(|_| "не найдена домашняя папка".to_string())?;
    let папка = PathBuf::from(дом).join("Library").join("LaunchAgents");
    let файл = папка.join("top.cryvpn.app.plist");

    if !включить {
        let _ = std::fs::remove_file(файл);
        return Ok(());
    }

    let путь = std::env::current_exe().map_err(|e| e.to_string())?;
    let текст = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>top.cryvpn.app</string>
  <key>ProgramArguments</key><array><string>{}</string></array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"#,
        путь.display()
    );
    std::fs::create_dir_all(&папка).map_err(|e| e.to_string())?;
    std::fs::write(файл, текст).map_err(|e| format!("не удалось настроить автозапуск: {e}"))
}

/// Linux: ярлык в папке автозапуска рабочего стола. Так устроен
/// автозапуск в GNOME, KDE, XFCE и остальных — общий для них стандарт.
#[cfg(target_os = "linux")]
fn автозапуск(включить: bool) -> Result<(), String> {
    let дом = std::env::var("HOME").map_err(|_| "не найдена домашняя папка".to_string())?;
    let папка = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|п| !п.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(дом).join(".config"))
        .join("autostart");
    let файл = папка.join("cryvpn.desktop");

    if !включить {
        let _ = std::fs::remove_file(файл);
        return Ok(());
    }

    // AppImage запускается из временной точки подключения, которая после
    // выхода исчезает. Настоящий путь к файлу он сообщает сам.
    let путь = std::env::var("APPIMAGE")
        .ok()
        .filter(|п| !п.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .ok_or("не найден путь к приложению")?;
    let путь = путь.display().to_string();
    if путь.contains('"') || путь.contains('\n') {
        return Err("В пути к приложению есть кавычка — автозапуск не настроить".into());
    }
    let текст = format!(
        "[Desktop Entry]\nType=Application\nName=CryVPN\nExec=\"{путь}\"\nIcon=cryvpn\nX-GNOME-Autostart-enabled=true\n"
    );
    std::fs::create_dir_all(&папка).map_err(|e| e.to_string())?;
    std::fs::write(файл, текст).map_err(|e| format!("не удалось настроить автозапуск: {e}"))
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn автозапуск(_включить: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod проверки {
    use super::*;

    #[test]
    fn выбор_днс() {
        assert_eq!(адреса_днс(""), ["1.1.1.1", "8.8.8.8"]);
        assert_eq!(адреса_днс("google"), ["8.8.8.8", "8.8.4.4"]);
        assert_eq!(адреса_днс("adguard"), ["94.140.14.14", "94.140.15.15"]);
        assert_eq!(адреса_днс("77.88.8.8"), ["77.88.8.8"]);
        assert_eq!(адреса_днс(" 77.88.8.8 , 77.88.8.1 "), ["77.88.8.8", "77.88.8.1"]);
        // Мусор, домены и лишние адреса не проходят — остаётся «по умолчанию».
        for плохо in ["dns.google", "1.2.3", "1.1.1.1,2.2.2.2,3.3.3.3", "999.1.1.1", "1.1.1.1; rm -rf"] {
            assert_eq!(адреса_днс(плохо), ["1.1.1.1", "8.8.8.8"], "{плохо}");
            assert!(свои_адреса(плохо).is_none(), "{плохо}");
        }
    }
}
