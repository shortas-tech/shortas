#!/bin/sh
# Runs nginx. When asked to stop, /health fails at once, but requests are still
# answered for APP__SHUTDOWN__ACCEPT_SECONDS, so that load balancers can notice.
# Then nginx finishes the open ones and exits.
stop() {
    touch /tmp/stopping
    sleep "${APP__SHUTDOWN__ACCEPT_SECONDS:-0}"
    nginx -s quit
}

rm -f /tmp/stopping
nginx -g 'daemon off;' &
trap stop TERM INT QUIT
# The first wait ends when the signal arrives, the second when nginx does.
wait $!
wait $!
