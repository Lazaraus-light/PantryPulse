import type { ReactNode } from "react";
import { NavButton } from "../components/ui";
import { appRoutes, titleForScreen, type Screen } from "../routes/routes";

export function AppLayout({
  activeScreen,
  children,
  loading,
  notice,
  onNavigate,
  serverStatus
}: {
  activeScreen: Screen;
  children: ReactNode;
  loading: boolean;
  notice: string;
  onNavigate: (screen: Screen) => void;
  serverStatus: "checking" | "online" | "offline";
}) {
  return (
    <div className="app-shell">
      <header className="topbar">
        <div>
          <p className="eyebrow">PantryPulse</p>
          <h1>{titleForScreen(activeScreen)}</h1>
        </div>
        <div className="topbar-actions">
          <span className={`status-dot ${serverStatus}`} aria-label={`Backend ${serverStatus}`} />
        </div>
      </header>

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
