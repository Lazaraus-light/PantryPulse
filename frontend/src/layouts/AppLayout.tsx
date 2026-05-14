import { LogOut, RefreshCw, Shield } from "lucide-react";
import type { ReactNode } from "react";
import { ThemeSelector } from "../components/ThemeSelector";
import { NavButton, StatusPill } from "../components/ui";
import { appRoutes, titleForScreen, type Screen } from "../routes/routes";
import type { FederationStatus, User } from "../types";

export function AppLayout({
  activeScreen,
  children,
  federation,
  loading,
  notice,
  onNavigate,
  onRefresh,
  onSignOut,
  serverStatus,
  user
}: {
  activeScreen: Screen;
  children: ReactNode;
  federation: FederationStatus | null;
  loading: boolean;
  notice: string;
  onNavigate: (screen: Screen) => void;
  onRefresh: () => void;
  onSignOut: () => void;
  serverStatus: "checking" | "online" | "offline";
  user: User;
}) {
  return (
    <div className="app-shell">
      <header className="topbar">
        <div>
          <p className="eyebrow">PantryPulse</p>
          <h1>{titleForScreen(activeScreen)}</h1>
        </div>
        <div className="topbar-actions">
          <ThemeSelector />
          <StatusPill label={serverStatus} tone={serverStatus === "online" ? "good" : "warn"} />
          <button className="icon-button" onClick={onRefresh} aria-label="Refresh data">
            <RefreshCw size={18} />
          </button>
          <button className="icon-button" onClick={onSignOut} aria-label="Sign out">
            <LogOut size={18} />
          </button>
        </div>
      </header>

      <section className="privacy-strip">
        <StatusPill label="local-only default" tone="good" icon={<Shield size={14} />} />
        <StatusPill
          label={federation?.enabled ? "federation on" : "federation off"}
          tone={federation?.enabled ? "warn" : "neutral"}
        />
        <StatusPill label={user.role} tone={user.role === "admin" ? "accent" : "neutral"} />
      </section>

      {notice ? <p className="notice">{notice}</p> : null}

      <main>{children}</main>

      <nav className="bottom-nav" aria-label="Main">
        {appRoutes.map((route) => (
          <NavButton
            active={activeScreen === route.id}
            emphasized={route.id === "add"}
            icon={route.icon}
            key={route.id}
            label={route.label}
            onClick={() => onNavigate(route.id)}
          />
        ))}
      </nav>

      {loading ? <div className="loading-bar" /> : null}
    </div>
  );
}
