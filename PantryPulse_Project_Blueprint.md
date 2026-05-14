# PantryPulse — Project Plan and Development Blueprint

## Overview

PantryPulse is a privacy-first, self-hostable, phone-first food logging and health tracking platform.

The application focuses on:

- Fast food logging
- Barcode scanning
- Nutrition tracking and macro analysis
- Wearable integrations
- Household collaboration
- Optional federation between households
- Privacy-first architecture
- Docker/self-hosted deployments

The application is designed primarily as a web application using React for the frontend and Rust for the backend.

---

# Core Product Goals

## Primary Goals

- Make food logging fast and frictionless
- Support privacy-first self-hosting
- Provide meaningful macro and health insights
- Integrate with wearable ecosystems
- Support household collaboration
- Support federation between trusted groups
- Maintain modular and scalable architecture

---

# Technical Stack

## Frontend

### Technology

- React
- TypeScript
- Vite
- PWA-capable architecture
- Mobile-first responsive design

### Frontend Features

- Barcode scanner
- Nutrition label scanner
- Camera access
- Fast meal logging
- Macro dashboards
- Goal dashboards
- Household management UI
- Admin settings panel
- Privacy controls
- Federation settings

---

## Backend

### Technology

- Rust
- Axum framework
- Tokio async runtime
- SQLx
- PostgreSQL
- Serde
- Tower middleware
- Utoipa OpenAPI generation

### Rust Crates

```toml
axum
tokio
sqlx
serde
serde_json
tower
tower-http
utoipa
argon2
jsonwebtoken
tracing
reqwest
uuid
chrono
```

---

## Database

### Primary Database

- PostgreSQL

### Optional Services

- Redis (optional queue/cache)
- MinIO (optional object storage)
- OCR service container
- AI service container

---

# Deployment Model

## Deployment Types

### Personal

Single-user local deployment.

### Household

Multi-user household deployment.

### Federated

Multiple households connected through opt-in federation.

### Developer

Development/testing environment with expanded debugging options.

---

# Docker Deployment Requirements

The project must include:

- Dockerfiles
- Docker Compose files
- Environment templates
- Production deployment documentation
- Local deployment documentation
- Reverse proxy examples
- Backup documentation

---

# Docker Compose Configuration

Docker Compose and environment variables must control:

```env
APP_MODE=local
FEDERATION_ENABLED=false
ALLOW_PUBLIC_REGISTRATION=false
REGISTRATION_MODE=first_user_then_invite
HEALTH_CONNECT_ENABLED=true
SAMSUNG_HEALTH_ENABLED=true
GARMIN_ENABLED=false
OCR_ENABLED=true
AI_ASSIST_ENABLED=false
```

---

# Admin Configuration System

## Requirements

The application must support:

- Docker/env defaults
- Runtime admin settings
- Developer settings panel

## First User Admin Rule

If no activated users exist:

- The first activated user automatically becomes admin

Pseudo logic:

```text
if activated_user_count == 0:
    user.role = ADMIN
```

---

# Authentication Requirements

## Login Options

- Passkeys/WebAuthn
- Email/password
- Optional OIDC support later

## Privacy Requirements

- Private by default
- Session management
- Device management
- Encrypted secrets
- Export/delete account support

---

# Food Logging Features

## MVP Features

- Barcode scanning
- Food search
- Manual food entry
- Meal templates
- Serving size conversion
- Daily macro dashboard
- Calorie tracking
- Weight tracking

## Fast Logging Features

- Recent foods
- Favorite foods
- Frequent meals
- Copy yesterday
- Copy meal
- One-tap meal repeat
- Quick-add macros
- Shared household foods

Goal:

> A normal meal should be loggable in under 10 seconds.

---

# Barcode and Nutrition Database Strategy

## Lookup Order

```text
1. User foods
2. Household foods
3. Local instance foods
4. Central hosted foods
5. Open Food Facts
6. Manual entry
```

## Unknown Product Flow

If a barcode is missing:

- User scans barcode
- User manually enters product
- Or scans nutrition label
- Product becomes available locally
- Admin controls determine wider sharing

---

# OCR Nutrition Label Support

## Requirements

The application should support:

- Nutrition label photo capture
- OCR parsing
- Review before save
- Manual corrections
- Local storage
- Optional Open Food Facts contribution

## OCR Fields

- Calories
- Protein
- Carbs
- Sugar
- Fat
- Saturated fat
- Fiber
- Sodium/salt
- Serving size

---

# AI-Assisted Food Entry

## Optional Feature

Must be configurable:

```text
Disabled
Cloud AI provider
Local AI provider
Custom provider endpoint
```

## Use Cases

- OCR cleanup
- Natural language meal parsing
- Portion suggestions
- Meal estimation

## Important Rule

AI must never auto-save food entries without user confirmation.

---

# Macro and Health Analytics

## Core Analytics

- Calories
- Protein
- Carbs
- Fat
- Fiber
- Weight trends
- Calorie adherence
- Goal adherence

## Advanced Insights

- Protein consistency
- Sleep vs intake
- Workout recovery
- Steps vs intake
- Macro trends
- Meal timing patterns
- Weekly summaries

Example insights:

```text
You hit your protein target 6/7 days this week.
Your average intake is 14% below target.
```

---

# Goal System

## Supported Goals

- Weight loss
- Weight gain
- Maintenance
- Muscle gain
- Protein targets
- Step goals
- Workout frequency
- Macro consistency
- Habit goals

## Advanced Goal Features

- Workout day targets
- Rest day targets
- Calorie cycling
- Macro cycling
- Weekly calorie budgets
- Adaptive targets

---

# Household Features

## Opt-In Features

- Shared meals
- Shared recipes
- Shared food database
- Household challenges
- Step competitions
- Workout streaks
- Encouragement/reactions

Default behavior:

- Private individual logging

---

# Federation Features

## Opt-In Federation

Federation must never expose private data by default.

## Allowed Shared Data

- Goal completion
- Workout completion
- Weekly summaries
- Household challenge progress

## Never Shared Automatically

- Raw food logs
- Exact body weight
- Private notes
- API tokens

---

# Health Integrations

## Planned Providers

- Health Connect
- Samsung Health
- Garmin Health
- Mock providers
- Future Apple Health

## Supported Data Types

- Steps
- Workouts
- Weight
- Calories burned
- Sleep
- Body composition

## Architecture Requirement

All providers must use adapter interfaces.

---

# API Design

## API Style

- REST API first
- OpenAPI documented

## API Prefix

```text
/api/*
```

## Example Services

```text
/api/auth
/api/users
/api/foods
/api/meals
/api/goals
/api/health
/api/admin
/api/federation
```

---

# Suggested Backend Structure

```text
backend/
  src/
    auth/
    users/
    foods/
    meals/
    goals/
    health/
      providers/
    federation/
    privacy/
    admin/
    imports/
    exports/
    ocr/
    ai/
```

---

# Frontend Structure

```text
frontend/
  src/
    components/
    pages/
    layouts/
    hooks/
    services/
    contexts/
    routes/
    features/
```

---

# Import and Export Requirements

## Export Formats

- JSON
- CSV
- Full account export

## Import Sources

- CSV
- JSON
- Open Food Facts-compatible
- Future MyFitnessPal support
- Future Cronometer support
- Future LoseIt support

## Important Requirement

All imports must support preview before commit.

---

# Smart Privacy Controls

## Features

- Local-only indicator
- Federation status indicator
- Sharing permissions
- Device/session management
- Data export
- Data deletion
- Encrypted tokens
- Admin audit log

---

# Web Application Requirements

## Current Direction

Everything should remain web-first for now.

## PWA Goals

- Mobile-first UI
- Camera access
- Installable
- Responsive layouts

Native apps are deferred.

---

# Development Phases

# Phase 1 — MVP

## Goals

- Authentication
- Food logging
- Barcode scanning
- Macros
- Goals
- Admin system
- Docker deployment

## Deliverables

- React frontend
- Rust backend
- PostgreSQL integration
- Docker Compose
- API docs

---

# Phase 2 — Health Integrations

## Goals

- Health Connect support
- Samsung Health compatibility
- Garmin provider abstraction
- Workout syncing
- Weight syncing

---

# Phase 3 — OCR and AI

## Goals

- Nutrition label OCR
- OCR review flow
- Optional AI parsing
- Household food sharing

---

# Phase 4 — Household Features

## Goals

- Shared meals
- Shared recipes
- Challenges
- Household analytics

---

# Phase 5 — Federation

## Goals

- Federated household sharing
- Goal sharing
- Federation privacy controls

---

# Documentation Requirements

Codex must maintain documentation throughout the project.

## Required Documentation Files

### README.md

Project overview and setup.

### DEPLOYMENT.md

Deployment instructions.

### DOCKER.md

Docker and Docker Compose documentation.

### API.md

API documentation.

### ARCHITECTURE.md

System architecture documentation.

### SECURITY.md

Security and privacy model.

### CHANGELOG.md

Version and feature changes.

### PROGRESS.md

Project progress tracking.

---

# Progress Tracking Requirements

Codex must update `PROGRESS.md` after each completed phase.

Each phase entry should include:

- Completed tasks
- Remaining tasks
- Architecture decisions
- Known issues
- Technical debt
- New dependencies
- API changes
- Database changes

Example:

```markdown
# Phase 2 Complete

## Completed
- Health Connect provider
- Garmin abstraction
- Weight syncing

## Remaining
- Samsung integration

## Technical Notes
- Added provider abstraction layer
```

---

# Codex Build Prompt

## Instructions For Codex

You are building PantryPulse.

Requirements:

- Use React + TypeScript frontend
- Use Rust + Axum backend
- Use PostgreSQL
- Use Docker Compose
- Use REST APIs
- Generate OpenAPI documentation
- Mobile-first responsive UI
- Privacy-first architecture
- Self-hostable deployment support
- Household and federation support
- Modular architecture
- Write maintainable and documented code

You must:

- Create deployment documentation
- Create Dockerfiles
- Create Docker Compose files
- Create environment templates
- Document all APIs
- Document architecture decisions
- Maintain CHANGELOG.md
- Maintain PROGRESS.md after every phase
- Keep code modular and extensible
- Use adapter interfaces for health providers
- Implement admin runtime configuration
- Support local-only deployments
- Support optional federation
- Build for Raspberry Pi compatibility where possible

Do not:

- Hardcode secrets
- Assume cloud-only deployment
- Expose private data by default
- Automatically share health data
- Automatically trust OCR or AI parsing results

Prioritize:

1. Stability
2. Privacy
3. Maintainability
4. Fast logging UX
5. Self-hostability
6. API compatibility
7. Modular architecture
