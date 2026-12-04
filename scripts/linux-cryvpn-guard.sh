#!/bin/sh
# «Claude и ChatGPT только через VPN»: правила nftables — и больше ничего.
#
# Запускается с правами root через pkexec (см. linux-polkit.policy).
# Чтобы этим нельзя было воспользоваться не по делу, сценарий умеет ровно
# одно: поставить или снять свою таблицу inet cryvpn_guard. В доводах —
# только адреса (цифры, a-f, точки и двоеточия), они лишь пополняют список
# закрытых адресов ИИ. Сети Anthropic зашиты здесь.
#
# Закрыто: адреса ИИ на настоящих сетевых картах (ethernet, Wi-Fi — тоже
# ether, ppp). Туннели VPN (tun, WireGuard) и сама машина не тронуты: через
# VPN всё работает, без VPN — соединение сразу отклоняется. Остальной
# интернет не трогаем.
#
# Правила лежат в /etc/CryVPN/guard.nft; служба cryvpn-guard грузит их при
# загрузке системы, ещё до сети.
#
#   cryvpn-guard on [адрес…]   поставить (или обновить) правила
#   cryvpn-guard off           снять правила
set -u
TABLE="inet cryvpn_guard"
DIR=/etc/CryVPN
FILE="$DIR/guard.nft"
NFT="$(command -v nft || echo /usr/sbin/nft)"
[ -x "$NFT" ] || exit 4

case "${1:-}" in
  off)
    "$NFT" delete table $TABLE 2>/dev/null
    rm -f "$FILE"
    command -v systemctl >/dev/null 2>&1 && systemctl disable cryvpn-guard.service >/dev/null 2>&1
    exit 0
    ;;
  on) shift ;;
  *) exit 2 ;;
esac

[ "$#" -le 2000 ] || exit 2
V4="160.79.104.0/21, 153.61.208.0/20, 153.61.224.0/22, 209.249.57.0/24, 38.46.212.0/24, 38.84.152.0/24"
V6="2607:6bc0::/32"
for a in "$@"; do
  case "$a" in
    ''|*[!0-9A-Fa-f.:]*) exit 2 ;;
  esac
  [ "${#a}" -le 45 ] || exit 2
  case "$a" in
    *:*) V6="$V6, $a" ;;
    *.*.*.*) V4="$V4, $a" ;;
    *) exit 2 ;;
  esac
done

umask 022
mkdir -p "$DIR" || exit 1
TMP="$FILE.new"
# Первые две строки — замена таблицы одним действием: пустая таблица
# заводится, чтобы её можно было удалить, и сразу ставится новая.
cat > "$TMP" <<EOF || exit 1
table $TABLE
delete table $TABLE
table $TABLE {
  set ai4 { type ipv4_addr; flags interval; auto-merge; elements = { $V4 } }
  set ai6 { type ipv6_addr; flags interval; auto-merge; elements = { $V6 } }
  chain out {
    type filter hook output priority 0; policy accept;
    meta oiftype { ether, ppp } ip daddr @ai4 reject with icmpx type admin-prohibited
    meta oiftype { ether, ppp } ip6 daddr @ai6 reject with icmpx type admin-prohibited
  }
}
EOF
"$NFT" -f "$TMP" || { rm -f "$TMP"; exit 1; }
mv -f "$TMP" "$FILE" || exit 1
command -v systemctl >/dev/null 2>&1 && systemctl enable cryvpn-guard.service >/dev/null 2>&1
exit 0
