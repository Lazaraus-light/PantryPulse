FROM node:26-alpine AS builder

WORKDIR /app
ARG VITE_API_BASE_URL=/api
ENV VITE_API_BASE_URL=${VITE_API_BASE_URL}
COPY package*.json ./
RUN npm ci
COPY index.html vite.config.ts tsconfig.json tsconfig.node.json ./
COPY public ./public
COPY src ./src
RUN npm run build

FROM nginx:1.30-alpine AS runtime
RUN apk upgrade --no-cache
ENV NGINX_SERVER_NAME=_
COPY nginx.conf /etc/nginx/templates/default.conf.template
COPY nginx-https.conf /etc/nginx/pantrypulse/https.conf.template
COPY --chmod=755 docker/15-pantrypulse-tls.envsh /docker-entrypoint.d/15-pantrypulse-tls.envsh
COPY --from=builder /app/dist /usr/share/nginx/html
EXPOSE 80 443
