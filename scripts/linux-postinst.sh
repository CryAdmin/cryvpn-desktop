#!/bin/sh
# Выполняется установщиком пакета (.deb и .rpm) после раскладки файлов.
#
# Ядру выдаётся одно право — управлять сетью: без него не создать
# туннельный адаптер и не прописать маршруты. Благодаря этому приложение
# поднимает VPN от имени самого человека и не просит пароль администратора.
# Не вышло выдать (нет setcap, раздел без поддержки) — не беда: приложение
# заметит это само и попросит пароль при подключении.
SC="$(command -v setcap || echo /usr/sbin/setcap)"
if [ -x "$SC" ] && [ -f /usr/lib/CryVPN/resources/xray ]; then
  "$SC" cap_net_admin,cap_net_raw+ep /usr/lib/CryVPN/resources/xray || true
fi
# Сценарий, задающий DNS туннеля: запускать его должны мочь, менять — нет.
[ -f /usr/lib/CryVPN/cryvpn-dns ] && chown root:root /usr/lib/CryVPN/cryvpn-dns && chmod 755 /usr/lib/CryVPN/cryvpn-dns
# Сценарий защиты ИИ — так же: запускать можно, менять нельзя.
[ -f /usr/lib/CryVPN/cryvpn-guard ] && chown root:root /usr/lib/CryVPN/cryvpn-guard && chmod 755 /usr/lib/CryVPN/cryvpn-guard
command -v systemctl >/dev/null 2>&1 && systemctl daemon-reload >/dev/null 2>&1
exit 0
