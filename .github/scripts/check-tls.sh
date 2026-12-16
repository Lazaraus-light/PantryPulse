#!/bin/sh
# Checks the HTTPS settings of a frontend image with real handshakes:
# post-quantum key exchange is used whenever the client supports it, older
# clients still get in, and TLS 1.2 is refused.
#
# Usage: .github/scripts/check-tls.sh IMAGE
#
# Server and client both run inside the container, so this needs no published
# ports and also works when the job itself runs in a container.
set -eu

docker run --rm -i --add-host backend:127.0.0.1 --entrypoint sh "$1" -eu <<'SCRIPT'
apk add --no-cache --quiet openssl < /dev/null
mkdir -p /etc/pantrypulse/tls
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 1 \
  -subj /CN=localhost -keyout /etc/pantrypulse/tls/key.pem \
  -out /etc/pantrypulse/tls/cert.pem 2> /dev/null
/docker-entrypoint.sh nginx < /dev/null > /tmp/nginx.log 2>&1 || { cat /tmp/nginx.log; exit 1; }

failed=0
# check DESCRIPTION EXPECTED_OUTPUT S_CLIENT_OPTION...
check() {
  description="$1"
  expected="$2"
  shift 2
  output="$(openssl s_client -connect 127.0.0.1:443 "$@" < /dev/null 2>&1 || true)"
  if printf '%s' "$output" | grep -q "$expected"; then
    echo "ok: $description"
  else
    echo "FAILED: $description (expected: $expected)"
    printf '%s\n' "$output" | grep -E '^New, |group|alert|error' || true
    failed=1
  fi
}

post_quantum='Negotiated TLS1.3 group: X25519MLKEM768'
check 'post-quantum key exchange' "$post_quantum" -groups X25519MLKEM768:X25519
check 'post-quantum even if the client prefers X25519' "$post_quantum" -groups X25519:X25519MLKEM768
check 'clients without post-quantum support' '^New, TLSv1.3' -groups X25519
check 'TLS 1.2 is refused' 'alert protocol version' -tls1_2
exit "$failed"
SCRIPT
