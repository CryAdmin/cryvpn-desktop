#!/bin/sh
# Выполняется перед удалением пакета (.deb и .rpm).
#
# Удаляют CryVPN совсем — снимаем правила защиты ИИ (cryvpn-guard), иначе
# Claude и ChatGPT остались бы закрыты без программы, которая их открывает.
# При обновлении пакета не трогаем: защита должна работать и дальше.
# deb передаёт «remove» или «purge», rpm — число оставшихся копий (0).
case "${1:-}" in
  remove|purge|0)
    [ -x /usr/lib/CryVPN/cryvpn-guard ] && /usr/lib/CryVPN/cryvpn-guard off
    ;;
esac
exit 0
