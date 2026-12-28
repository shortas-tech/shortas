# Build stage
FROM node:26-alpine AS builder

WORKDIR /app

# Copy package files
COPY package*.json ./

# Install dependencies
RUN npm ci

# Copy source code
COPY . .

# Build the application, and once more with the draft policies
RUN npm run build && LEGAL_DRAFTS=true npx vite build --outDir build-drafts

# Production stage
FROM nginx:alpine

# Copy custom nginx config
COPY nginx.conf /etc/nginx/conf.d/default.conf

# Copy built assets from builder stage
COPY --from=builder /app/build /usr/share/nginx/html
# Not served unless entrypoint.sh is told to, and not released to AWS.
COPY --from=builder /app/build-drafts /usr/share/nginx/drafts

# Entrypoint injects Docker Compose env into env.js at runtime
COPY entrypoint.sh /entrypoint.sh
RUN chmod +x /entrypoint.sh

# Expose port 80
EXPOSE 80

ENTRYPOINT ["/entrypoint.sh"]
