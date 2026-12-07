#!/bin/sh
set -eu

HTTP_CONF="/etc/nginx/conf.d/default.conf"
HTTP_TEMPLATE="/etc/nginx/default.http.conf"
SSL_CONF="/etc/nginx/conf.d/ssl.conf"
LIVE_DIR="/etc/letsencrypt/live"
LAST_FINGERPRINT=""

compute_fingerprint() {
    if [ ! -d "$LIVE_DIR" ]; then
        echo ""
        return
    fi
    fp=""
    for dir in "$LIVE_DIR"/*; do
        [ -d "$dir" ] || continue
        cert="$dir/fullchain.pem"
        key="$dir/privkey.pem"
        if [ -f "$cert" ] && [ -f "$key" ]; then
            m_cert=$(stat -c '%Y' "$cert" 2>/dev/null || echo "0")
            m_key=$(stat -c '%Y' "$key" 2>/dev/null || echo "0")
            fp="${fp}${dir}:${m_cert}:${m_key};"
        fi
    done
    echo "$fp"
}

write_ssl_conf() {
    tmp_ssl="${SSL_CONF}.tmp"
    tmp_http="${HTTP_CONF}.tmp"

    cat > "$tmp_ssl" <<'EOF'
server {
    listen 443 ssl default_server;
    server_name _;
    ssl_reject_handshake on;
}
EOF

    cat > "$tmp_http" <<'EOF'
server {
    listen 80 default_server;
    server_name _;

    location ^~ /.well-known/acme-challenge/ {
        root /var/www/certbot;
        default_type "text/plain";
        try_files $uri =404;
    }

    location / {
        return 403;
    }
}
EOF

    has_domains="false"

    for dir in "$LIVE_DIR"/*; do
        [ -d "$dir" ] || continue
        domain=$(basename "$dir")
        cert="$dir/fullchain.pem"
        key="$dir/privkey.pem"
        if [ -f "$cert" ] && [ -f "$key" ]; then
            has_domains="true"
            cat >> "$tmp_http" <<EOF
server {
    listen 80;
    server_name ${domain};

    location ^~ /.well-known/acme-challenge/ {
        root /var/www/certbot;
        default_type "text/plain";
        try_files \$uri =404;
    }

    location / {
        return 301 https://\$host\$request_uri;
    }
}
EOF
            cat >> "$tmp_ssl" <<EOF
server {
    listen 443 ssl;
    http2 on;
    server_name ${domain};

    ssl_certificate ${cert};
    ssl_certificate_key ${key};
    ssl_protocols TLSv1.2 TLSv1.3;
    ssl_prefer_server_ciphers on;

    client_max_body_size 30M;

    root /usr/share/nginx/html;
    index index.html;

    location ^~ /.well-known/acme-challenge/ {
        root /var/www/certbot;
        default_type "text/plain";
        try_files \$uri =404;
    }

    location /api/ {
        proxy_pass http://backend:8080/api/;
        proxy_http_version 1.1;
        proxy_connect_timeout 30s;
        proxy_send_timeout 180s;
        proxy_read_timeout 180s;
        proxy_set_header Host \$host;
        proxy_set_header X-Real-IP \$remote_addr;
        proxy_set_header X-Forwarded-For \$proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto \$scheme;
    }

    location / {
        try_files \$uri \$uri/ /index.html;
    }
}
EOF
        fi
    done

    if [ "$has_domains" = "true" ]; then
        mv "$tmp_ssl" "$SSL_CONF"
        mv "$tmp_http" "$HTTP_CONF"
        if nginx -t >/dev/null 2>&1; then
            # Allow any in-flight HTTP-01 / setup/issue-ssl response to flush before reloading Nginx
            sleep 3
            nginx -s reload >/dev/null 2>&1 || true
        else
            rm -f "$SSL_CONF"
            if [ -f "$HTTP_TEMPLATE" ]; then
                cp "$HTTP_TEMPLATE" "$HTTP_CONF"
            fi
        fi
    else
        rm -f "$tmp_ssl" "$tmp_http" "$SSL_CONF"
        if [ -f "$HTTP_TEMPLATE" ]; then
            cp "$HTTP_TEMPLATE" "$HTTP_CONF"
        fi
    fi
}

sync_ssl_config() {
    current_fp=$(compute_fingerprint)
    if [ "$current_fp" != "$LAST_FINGERPRINT" ]; then
        LAST_FINGERPRINT="$current_fp"
        if [ -n "$current_fp" ]; then
            write_ssl_conf
        else
            rm -f "$SSL_CONF"
            if [ -f "$HTTP_TEMPLATE" ]; then
                cp "$HTTP_TEMPLATE" "$HTTP_CONF"
            fi
            nginx -s reload >/dev/null 2>&1 || true
        fi
    fi
}

# Sync before starting Nginx so container restarts keep HTTPS + IP-blocking active immediately
sync_ssl_config

# Watch /etc/letsencrypt/live every 5s to auto-enable HTTPS + IP-blocking after wizard SSL issuance
(
    while true; do
        sleep 5
        sync_ssl_config
    done
) &

exec nginx -g "daemon off;"
