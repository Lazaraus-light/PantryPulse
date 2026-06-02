import type { HealthProvider } from "../../types";

export function HealthProviderConnectionPrompt({ providers }: { providers: HealthProvider[] }) {
  const connectionProviders = providers.filter((provider) => provider.id !== "mock");

  return (
    <section className="panel">
      <div className="section-heading">
        <h2>Connections</h2>
        <span>{connectionProviders.length} providers</span>
      </div>
      <div className="provider-grid">
        {connectionProviders.length === 0 ? (
          <p className="empty-state">No health providers are available.</p>
        ) : (
          connectionProviders.map((provider) => {
            const connected = provider.status === "connected" || Boolean(provider.last_synced_at);
            return (
              <article className="provider-row" key={provider.id}>
                <div>
                  <strong>{provider.display_name}</strong>
                  <span>{provider.display_name} is {connected ? "connected" : "not connected"}.</span>
                </div>
              </article>
            );
          })
        )}
      </div>
    </section>
  );
}
