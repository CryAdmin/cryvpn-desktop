//! Системный прокси Windows — для способа «без адаптера».
//!
//! Прокси Windows — настройка пользователя, её видят браузеры и большинство
//! программ. Прежние значения запоминаем в файл до того, как поменять, и
//! возвращаем при отключении. Файл переживает падение приложения: при
//! следующем запуске прокси вернётся сам (см. core::вылечить_после_падения).
//! Иначе после падения человек остался бы с прокси, ведущим в никуда, — и
//! без интернета в браузере.

use serde::{Deserialize, Serialize};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ,
    RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};

const КЛЮЧ: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

/// Свой компьютер и домашняя сеть — без прокси.
const ИСКЛЮЧЕНИЯ: &str = "localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;192.168.*;100.*;<local>";

#[derive(Serialize, Deserialize)]
struct Прежнее {
    включён: u32,
    сервер: Option<String>,
    исключения: Option<String>,
    автонастройка: Option<String>,
}

fn файл() -> Option<std::path::PathBuf> {
    crate::paths::папка_данных().map(|п| п.join("proxy.prev.json"))
}

fn широкая(текст: &str) -> Vec<u16> {
    текст.encode_utf16().chain(std::iter::once(0)).collect()
}

fn прочитать_строку(имя: &str) -> Option<String> {
    let ключ = широкая(КЛЮЧ);
    let имя = широкая(имя);
    let mut размер: u32 = 0;
    // SAFETY: строки заканчиваются нулём; первый вызов только узнаёт размер.
    let код = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, ключ.as_ptr(), имя.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut размер)
    };
    if код != 0 || размер == 0 {
        return None;
    }
    let mut место = vec![0u16; (размер as usize).div_ceil(2)];
    // SAFETY: место выделено по размеру, который назвала система.
    let код = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            ключ.as_ptr(),
            имя.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            место.as_mut_ptr().cast(),
            &mut размер,
        )
    };
    if код != 0 {
        return None;
    }
    let длина = место.iter().position(|&с| с == 0).unwrap_or(место.len());
    Some(String::from_utf16_lossy(&место[..длина]))
}

fn прочитать_число(имя: &str) -> Option<u32> {
    let ключ = широкая(КЛЮЧ);
    let имя = широкая(имя);
    let mut число: u32 = 0;
    let mut размер: u32 = 4;
    // SAFETY: строки заканчиваются нулём, число — наша переменная.
    let код = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            ключ.as_ptr(),
            имя.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut число as *mut u32).cast(),
            &mut размер,
        )
    };
    (код == 0).then_some(число)
}

fn записать_строку(имя: &str, значение: &str) -> Result<(), String> {
    let ключ = широкая(КЛЮЧ);
    let имя_ш = широкая(имя);
    let данные = широкая(значение);
    // SAFETY: все строки заканчиваются нулём, размер — в байтах вместе с нулём.
    let код = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            ключ.as_ptr(),
            имя_ш.as_ptr(),
            REG_SZ,
            данные.as_ptr().cast(),
            (данные.len() * 2) as u32,
        )
    };
    if код == 0 { Ok(()) } else { Err(format!("не удалось записать {имя} (код {код})")) }
}

fn записать_число(имя: &str, значение: u32) -> Result<(), String> {
    let ключ = широкая(КЛЮЧ);
    let имя_ш = широкая(имя);
    // SAFETY: строки заканчиваются нулём, число живо до конца вызова.
    let код = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            ключ.as_ptr(),
            имя_ш.as_ptr(),
            REG_DWORD,
            (&значение as *const u32).cast(),
            4,
        )
    };
    if код == 0 { Ok(()) } else { Err(format!("не удалось записать {имя} (код {код})")) }
}

fn стереть(имя: &str) {
    let ключ = широкая(КЛЮЧ);
    let имя = широкая(имя);
    // SAFETY: строки заканчиваются нулём. Значения могло и не быть — это не беда.
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, ключ.as_ptr(), имя.as_ptr()) };
}

/// Сообщить программам, что настройки прокси поменялись: без этого
/// браузеры подхватили бы их только после перезапуска.
fn оповестить() {
    use windows_sys::Win32::Networking::WinInet::{InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED};
    // SAFETY: оба вызова без данных — так их и задумала система.
    unsafe {
        InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_SETTINGS_CHANGED, std::ptr::null(), 0);
        InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_REFRESH, std::ptr::null(), 0);
    }
}

/// Направить прокси Windows в Xray на своём компьютере.
pub fn поставить(порт: u16) -> Result<(), String> {
    let п = файл().ok_or("не найдена папка данных приложения")?;
    // Файл уже есть — значит, прокси сейчас наш (переподключение или
    // падение). Перезаписать его значило бы потерять настоящие прежние
    // настройки человека.
    if !п.exists() {
        let прежнее = Прежнее {
            включён: прочитать_число("ProxyEnable").unwrap_or(0),
            сервер: прочитать_строку("ProxyServer"),
            исключения: прочитать_строку("ProxyOverride"),
            автонастройка: прочитать_строку("AutoConfigURL"),
        };
        let текст = serde_json::to_string(&прежнее).map_err(|e| e.to_string())?;
        std::fs::write(&п, текст).map_err(|e| format!("не удалось запомнить настройки прокси: {e}"))?;
    }
    let итог = (|| {
        записать_строку("ProxyServer", &format!("127.0.0.1:{порт}"))?;
        записать_строку("ProxyOverride", ИСКЛЮЧЕНИЯ)?;
        // Сценарий автонастройки перебил бы наш прокси.
        стереть("AutoConfigURL");
        записать_число("ProxyEnable", 1)
    })();
    оповестить();
    if let Err(беда) = итог {
        вернуть();
        return Err(format!("Не удалось включить системный прокси: {беда}"));
    }
    Ok(())
}

/// Вернуть прокси, каким он был до нас. Ничего не меняли — ничего не делаем.
pub fn вернуть() {
    let Some(п) = файл() else { return };
    let Ok(текст) = std::fs::read_to_string(&п) else { return };
    if let Ok(прежнее) = serde_json::from_str::<Прежнее>(&текст) {
        let _ = записать_число("ProxyEnable", прежнее.включён);
        match прежнее.сервер {
            Some(с) => {
                let _ = записать_строку("ProxyServer", &с);
            }
            None => стереть("ProxyServer"),
        }
        match прежнее.исключения {
            Some(и) => {
                let _ = записать_строку("ProxyOverride", &и);
            }
            None => стереть("ProxyOverride"),
        }
        if let Some(а) = прежнее.автонастройка {
            let _ = записать_строку("AutoConfigURL", &а);
        }
    } else {
        // Файл испорчен — главное, выключить наш прокси.
        let _ = записать_число("ProxyEnable", 0);
    }
    оповестить();
    let _ = std::fs::remove_file(п);
}
