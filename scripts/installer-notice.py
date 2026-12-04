"""Страница установщика Windows «что программа меняет в системе».

Текст здесь, установщик берёт src-tauri/windows/notice.rtf (RTF показывают
и NSIS, и MSI; кириллица — через \\uN, иначе MSI её коверкает).
Запуск: python3 scripts/installer-notice.py
"""

from pathlib import Path

TEXT = """\
**CryVPN — что программа меняет в системе**

Пока VPN включён, CryVPN:
• создаёт сетевой адаптер «CryVPN» (драйвер Wintun) и направляет через него интернет и DNS;
• ставит фильтры в сетевой экран Windows (WFP): DNS и IPv6 только через туннель, а с «Защитой от утечки» — весь интернет только через VPN;
• в режиме «Системный прокси» меняет настройку прокси Windows.
Выключили VPN или закрыли программу — всё это снимается, прежний прокси возвращается.

По вашему выбору в настройках:
• задание планировщика «CryVPNAutostart» (галка «Запускать вместе с Windows»);
• служба «CryVPN Guard AI» в Program Files\\CryVPN Guard (галка «Claude и ChatGPT только через VPN»): правила сетевого экрана, которые не пускают Claude, ChatGPT и Copilot в интернет мимо VPN, даже когда CryVPN закрыт. Чтобы находить их адреса, служба спрашивает имена этих сервисов у 1.1.1.1 и 8.8.8.8.
Ссылки cryvpn:// открываются в CryVPN. Программа работает с правами администратора: без них не создать сетевой адаптер.

**Данные.** CryVPN обращается только к серверам сервиса CryVPN (вход, подписка, VPN-серверы) и к GitHub (проверка обновлений, без данных о вас). Аналитики, рекламы и счётчиков нет. Подробно: https://github.com/CryAdmin/cryvpn-desktop#privacy-policy

**Удаление:** «Параметры → Приложения → CryVPN» убирает программу, задание автозапуска, свою службу защиты с её правилами и ссылки cryvpn://.

Лицензия: GNU GPL-3.0 — https://github.com/CryAdmin/cryvpn-desktop/blob/main/LICENSE

**CryVPN — what it changes on your system**

While the VPN is on, CryVPN:
• creates the "CryVPN" network adapter (Wintun driver) and routes internet traffic and DNS through it;
• adds Windows Filtering Platform filters: DNS and IPv6 only through the tunnel, and with "Leak protection" all internet traffic only through the VPN;
• in "System proxy" mode, changes the Windows proxy setting.
Turning the VPN off or closing the app removes all of this and restores the previous proxy.

Only if you enable them in settings:
• "Start with Windows": a scheduled task "CryVPNAutostart";
• "Claude and ChatGPT only through VPN": the "CryVPN Guard AI" service in Program Files\\CryVPN Guard. Its firewall rules keep Claude, ChatGPT and Copilot from going online outside the VPN, even when CryVPN is closed. To find their addresses, it asks 1.1.1.1 and 8.8.8.8 for these services' host names.
cryvpn:// links open in CryVPN. The app runs as administrator, which is required to create the network adapter.

**Data.** CryVPN connects only to the CryVPN service (sign-in, subscription, VPN servers) and to GitHub (update check, no personal data). No analytics, ads or trackers. Privacy policy: https://github.com/CryAdmin/cryvpn-desktop#privacy-policy

**Uninstall:** Settings → Apps → CryVPN removes the app, the autostart task, its own protection service with its rules, and cryvpn:// links.

License: GNU GPL-3.0
"""


def rtf(text: str) -> str:
    out = []
    for line in text.splitlines():
        parts = line.split("**")
        chunk = ""
        for i, part in enumerate(parts):
            esc = "".join(
                c if c.isascii() and c not in "\\{}" else (f"\\{c}" if c in "\\{}" else f"\\u{ord(c) if ord(c) < 32768 else ord(c) - 65536}?")
                for c in part
            )
            chunk += (r"{\b " + esc + "}") if i % 2 else esc
        out.append(chunk + r"\par")
    return r"{\rtf1\ansi\deff0{\fonttbl{\f0\fswiss Segoe UI;}}\f0\fs18" + "\n" + "\n".join(out) + "\n}\n"


if __name__ == "__main__":
    dst = Path(__file__).resolve().parent.parent / "src-tauri" / "windows" / "notice.rtf"
    dst.write_text(rtf(TEXT), encoding="ascii")
    print(dst)
