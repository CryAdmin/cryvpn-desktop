//! Чем поднимать туннель, если встроенный TUN самого Xray не подходит.
//!
//! По умолчанию работает Xray: сам создаёт адаптер и сам ведёт трафик.
//! Здесь — запасные способы для компьютеров, где это не выходит. Соединение
//! с сервером во всех них держит тот же Xray, с теми же правилами подписки,
//! поэтому работают все серверы, в том числе XHTTP. Меняется только то, как
//! трафик системы попадает в Xray:
//!
//! - **sing-box** берёт на себя адаптер, маршруты и DNS, а соединения
//!   передаёт Xray через локальный SOCKS. Помогает там, где адаптер Xray не
//!   поднимается: остатки другого VPN, антивирус, «файл уже существует».
//! - **Системный прокси** вовсе без адаптера: Windows сама отправляет
//!   браузеры и большинство программ в Xray. Последний выход, когда туннель
//!   не поднимается никак. Игры и программы, которые прокси не смотрят,
//!   идут мимо VPN — об этом сказано прямо в меню.
//!
//! Выбор хранится отдельным файлом, а не в общих настройках: окно настроек
//! сохраняет их целиком, и открытое в это время окно вернуло бы прежний
//! туннель.

use serde_json::{json, Value};

/// Порт, на котором Xray принимает соединения от sing-box.
pub const ПОРТ_ДЛЯ_SINGBOX: u16 = 10855;
/// Порты системного прокси: HTTP для Windows и SOCKS для программ, которые
/// умеют только его. Не 10808/10809: их занимают другие клиенты Xray.
pub const ПОРТ_HTTP_ПРОКСИ: u16 = 10857;
pub const ПОРТ_SOCKS_ПРОКСИ: u16 = 10858;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Движок {
    /// Встроенный TUN самого Xray — как было всегда.
    XrayTun,
    /// Адаптер и маршруты держит sing-box, соединения — Xray.
    SingBox,
    /// Без адаптера: системный прокси Windows ведёт в Xray.
    Прокси,
}

impl Движок {
    pub fn код(self) -> &'static str {
        match self {
            Движок::XrayTun => "xray",
            Движок::SingBox => "singbox",
            Движок::Прокси => "proxy",
        }
    }

    fn из_кода(код: &str) -> Option<Self> {
        доступные().into_iter().find(|д| д.код() == код.trim())
    }
}

/// Что умеет эта система. Первым всегда идёт способ по умолчанию.
pub fn доступные() -> Vec<Движок> {
    if cfg!(windows) {
        vec![Движок::XrayTun, Движок::SingBox, Движок::Прокси]
    } else {
        vec![Движок::XrayTun]
    }
}

fn файл() -> Option<std::path::PathBuf> {
    crate::paths::папка_данных().map(|п| п.join("engine.txt"))
}

/// Выбранный способ. Нет файла, непонятная запись или способ, которого на
/// этой системе нет, — значит, по умолчанию.
pub fn выбранный() -> Движок {
    файл()
        .and_then(|п| std::fs::read_to_string(п).ok())
        .and_then(|т| Движок::из_кода(&т))
        .unwrap_or(Движок::XrayTun)
}

pub fn запомнить(код: &str) -> Result<Движок, String> {
    let движок = Движок::из_кода(код).ok_or("Такого туннеля здесь нет")?;
    let п = файл().ok_or("не найдена папка данных приложения")?;
    if движок == Движок::XrayTun {
        // По умолчанию — значит, файла нет вовсе.
        let _ = std::fs::remove_file(п);
    } else {
        std::fs::write(п, движок.код()).map_err(|e| e.to_string())?;
    }
    Ok(движок)
}

/// Сниффинг, как у входа TUN: по нему Xray узнаёт имя сайта и ведёт его
/// правилами подписки, а не по одному адресу.
fn сниффинг() -> Value {
    json!({ "enabled": true, "destOverride": ["http", "tls", "quic"] })
}

/// Конфигурация Xray для работы за sing-box: вход TUN заменяем на SOCKS
/// для своего компьютера. Метка та же — правила, если ссылаются на вход,
/// продолжают работать. Остальное (учёт, правила, выходы) не трогаем.
pub fn xray_за_singbox(готовый: &mut Value) {
    заменить_вход_tun(
        готовый,
        vec![json!({
            "tag": "tun",
            "protocol": "socks",
            "listen": "127.0.0.1",
            "port": ПОРТ_ДЛЯ_SINGBOX,
            "settings": { "auth": "noauth", "udp": true, "ip": "127.0.0.1" },
            "sniffing": сниффинг()
        })],
    );
}

/// Конфигурация Xray для системного прокси: HTTP и SOCKS на своём
/// компьютере вместо TUN.
pub fn xray_прокси(готовый: &mut Value) {
    заменить_вход_tun(
        готовый,
        vec![
            json!({
                "tag": "tun",
                "protocol": "http",
                "listen": "127.0.0.1",
                "port": ПОРТ_HTTP_ПРОКСИ,
                "sniffing": сниффинг()
            }),
            json!({
                "tag": "socks",
                "protocol": "socks",
                "listen": "127.0.0.1",
                "port": ПОРТ_SOCKS_ПРОКСИ,
                "settings": { "auth": "noauth", "udp": true, "ip": "127.0.0.1" },
                "sniffing": сниффинг()
            }),
        ],
    );
}

fn заменить_вход_tun(готовый: &mut Value, новые: Vec<Value>) {
    let Some(входы) = готовый.get_mut("inbounds").and_then(|в| в.as_array_mut()) else {
        return;
    };
    let mut итог = Vec::new();
    for вход in входы.drain(..) {
        if вход.get("tag").and_then(|т| т.as_str()) == Some("tun") {
            итог.extend(новые.iter().cloned());
        } else {
            итог.push(вход);
        }
    }
    *входы = итог;
}

/// Сети, которые не заворачиваем в туннель: домашняя сеть, Tailscale,
/// служебные адреса. Как и с TUN самого Xray, где им достаются свои
/// маршруты, более точные, чем маршрут туннеля.
const МИМО_ТУННЕЛЯ: [&str; 6] = [
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "100.64.0.0/10",
    "169.254.0.0/16",
    "224.0.0.0/4",
];

/// Конфигурация sing-box.
///
/// - `имя` — имя адаптера; начинается с «CryVPN», по нему приложение
///   узнаёт свой адаптер (уборка маршрутов, проверка чужого VPN);
/// - `днс` — адреса DNS из настроек; спрашиваем их через Xray, как и с TUN
///   самого Xray, где вопросы к DNS адаптера уходят в ядро;
/// - `прямо_программы` — ядро Xray и программы «мимо VPN»: их трафик
///   sing-box отправляет напрямую. Ядро — обязательно, иначе его
///   соединения с сервером ушли бы обратно в туннель и встали кольцом;
/// - `прямо_адреса` — адреса серверов, вторая страховка от того же кольца.
///
/// Журнал — только предупреждения и ошибки: на уровне «info» sing-box пишет
/// каждый адрес, куда ходит человек. Пишет он в свой вывод, а вывод
/// приложение направляет в файл, как и у Xray.
pub fn конфиг_singbox(
    имя: &str,
    днс: &[String],
    прямо_программы: &[String],
    прямо_адреса: &[String],
) -> Value {
    let сервер_днс = днс.first().cloned().unwrap_or_else(|| "1.1.1.1".into());
    let mut правила = vec![
        json!({ "action": "sniff" }),
        json!({ "protocol": "dns", "action": "hijack-dns" }),
    ];
    if !прямо_программы.is_empty() {
        правила.push(json!({ "process_path": прямо_программы, "outbound": "напрямую" }));
    }
    if !прямо_адреса.is_empty() {
        let сети: Vec<String> = прямо_адреса
            .iter()
            .map(|а| if а.contains('/') { а.clone() } else { format!("{а}/32") })
            .collect();
        правила.push(json!({ "ip_cidr": сети, "outbound": "напрямую" }));
    }
    json!({
        "log": { "level": "warn", "timestamp": true },
        "dns": {
            "servers": [
                { "type": "udp", "tag": "vpn", "server": сервер_днс, "detour": "xray" },
                { "type": "local", "tag": "свой" }
            ],
            "final": "vpn",
            // Туннель несёт только IPv4: адреса IPv6 программам не нужны,
            // соединиться по ним всё равно не выйдет.
            "strategy": "ipv4_only"
        },
        "inbounds": [{
            "type": "tun",
            "tag": "tun",
            "interface_name": имя,
            "address": ["198.19.77.1/30"],
            "mtu": 1500,
            "auto_route": true,
            "strict_route": false,
            // gVisor не требует от сетевого экрана Windows разрешений на
            // входящие соединения: меньше мест, где что-то может мешать.
            "stack": "gvisor",
            "route_exclude_address": МИМО_ТУННЕЛЯ
        }],
        "outbounds": [
            { "type": "socks", "tag": "xray", "server": "127.0.0.1", "server_port": ПОРТ_ДЛЯ_SINGBOX, "version": "5" },
            { "type": "direct", "tag": "напрямую" }
        ],
        "route": {
            "rules": правила,
            "final": "xray",
            "auto_detect_interface": true,
            "default_domain_resolver": "свой"
        }
    })
}

#[cfg(test)]
mod проверки {
    use super::*;

    fn пример() -> Value {
        json!({
            "inbounds": [
                { "tag": "tun", "protocol": "tun", "settings": { "name": "CryVPN" } },
                { "tag": "учёт", "protocol": "dokodemo-door", "port": 10853 }
            ],
            "outbounds": [{ "tag": "proxy", "protocol": "vless" }]
        })
    }

    #[test]
    fn за_singbox_вместо_tun_socks_учёт_на_месте() {
        let mut к = пример();
        xray_за_singbox(&mut к);
        let входы = к["inbounds"].as_array().unwrap();
        assert_eq!(входы.len(), 2);
        assert_eq!(входы[0]["protocol"], "socks");
        assert_eq!(входы[0]["tag"], "tun");
        assert_eq!(входы[0]["port"], ПОРТ_ДЛЯ_SINGBOX);
        assert_eq!(входы[0]["listen"], "127.0.0.1");
        assert_eq!(входы[1]["tag"], "учёт");
        assert_eq!(к["outbounds"], пример()["outbounds"]);
    }

    #[test]
    fn прокси_http_и_socks_только_для_своего_компьютера() {
        let mut к = пример();
        xray_прокси(&mut к);
        let входы = к["inbounds"].as_array().unwrap();
        assert_eq!(входы.len(), 3);
        assert_eq!(входы[0]["protocol"], "http");
        assert_eq!(входы[1]["protocol"], "socks");
        assert!(входы[..2].iter().all(|в| в["listen"] == "127.0.0.1"));
        assert!(!входы.iter().any(|в| в["protocol"] == "tun"));
        assert_eq!(входы[2]["tag"], "учёт");
    }

    #[test]
    fn singbox_ядро_идёт_напрямую_остальное_в_xray() {
        let к = конфиг_singbox(
            "CryVPN",
            &["8.8.8.8".into()],
            &[r"C:\CryVPN\resources\xray.exe".into()],
            &["203.0.113.5".into()],
        );
        assert_eq!(к["route"]["final"], "xray");
        let правила = к["route"]["rules"].as_array().unwrap();
        assert!(правила.iter().any(|п| п["process_path"][0] == r"C:\CryVPN\resources\xray.exe"
            && п["outbound"] == "напрямую"));
        assert!(правила.iter().any(|п| п["ip_cidr"][0] == "203.0.113.5/32"));
        assert_eq!(к["inbounds"][0]["interface_name"], "CryVPN");
        assert_eq!(к["inbounds"][0]["address"][0], "198.19.77.1/30");
        assert_eq!(к["dns"]["servers"][0]["server"], "8.8.8.8");
        assert_eq!(к["dns"]["servers"][0]["detour"], "xray");
        assert_eq!(к["outbounds"][0]["server_port"], ПОРТ_ДЛЯ_SINGBOX);
        // Журнал не должен писать адреса сайтов.
        assert_eq!(к["log"]["level"], "warn");
    }

    #[test]
    fn без_списков_лишних_правил_нет() {
        let к = конфиг_singbox("CryVPN", &[], &[], &[]);
        assert_eq!(к["route"]["rules"].as_array().unwrap().len(), 2);
        assert_eq!(к["dns"]["servers"][0]["server"], "1.1.1.1");
    }

    #[test]
    fn по_умолчанию_xray() {
        assert_eq!(доступные()[0], Движок::XrayTun);
        assert_eq!(Движок::из_кода("непонятно"), None);
        assert_eq!(Движок::из_кода("xray"), Some(Движок::XrayTun));
    }
}
