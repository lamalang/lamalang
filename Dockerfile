FROM node:22-slim AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY docs ./docs
RUN npm run docs:build

FROM caddy:2-alpine
COPY --from=build /app/docs/.vitepress/dist /srv
CMD ["sh", "-c", "exec caddy file-server --root /srv --listen :${PORT:-3000}"]
