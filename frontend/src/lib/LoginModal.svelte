<script lang="ts">
  import { tick } from "svelte";
  import { authApi, type AuthUser } from "./api";
  import { validateUsernameClient } from "./auth";
  import { COLLECTIBLE_CARDS_ENABLED } from "./features";

  let {
    onauthenticated,
  }: {
    onauthenticated: (user: AuthUser) => void;
  } = $props();

  type Mode = "login" | "register";
  let mode = $state<Mode>("login");
  let username = $state("");
  let password = $state("");
  let passwordConfirm = $state("");
  let showPassword = $state(false);
  let showPasswordConfirm = $state(false);
  let busy = $state(false);
  let errorMessage = $state("");
  let usernameInputEl = $state<HTMLInputElement | null>(null);

  $effect(() => {
    // Beim Öffnen oder Modus-Wechsel immer Benutzername fokussieren.
    const _currentMode = mode;
    void _currentMode;
    tick().then(() => {
      usernameInputEl?.focus();
    });
  });

  function switchMode(next: Mode) {
    if (busy || mode === next) return;
    mode = next;
    errorMessage = "";
    password = "";
    passwordConfirm = "";
    showPassword = false;
    showPasswordConfirm = false;
  }

  function formatError(err: unknown): string {
    if (err instanceof Error) return err.message;
    const raw = String(err);
    return raw.replace(/^Error:\s*/i, "");
  }

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    errorMessage = "";

    const trimmedUser = username.trim();
    if (!trimmedUser) {
      errorMessage = "Bitte einen Benutzernamen eingeben.";
      return;
    }
    if (!password) {
      errorMessage = "Bitte ein Passwort eingeben.";
      return;
    }

    if (mode === "register") {
      try {
        validateUsernameClient(trimmedUser);
      } catch (err) {
        errorMessage = formatError(err);
        return;
      }
      if (password !== passwordConfirm) {
        errorMessage = "Die beiden Passwörter stimmen nicht überein.";
        return;
      }
    }

    busy = true;
    try {
      const user =
        mode === "login"
          ? await authApi.login(trimmedUser, password)
          : await authApi.register(trimmedUser, password);
      onauthenticated(user);
    } catch (err) {
      errorMessage = formatError(err);
    } finally {
      busy = false;
    }
  }
</script>

<!-- Blockierendes modales Login-Overlay: NICHT per ESC oder Backdrop-Klick schließbar -->
<div
  class="fixed inset-0 z-50 flex items-center justify-center bg-black/85 p-4 backdrop-blur-[2px]"
  role="dialog"
  aria-modal="true"
  aria-labelledby="login-modal-title"
  data-testid="login-modal">
  <div
    class="relative flex max-h-[calc(100dvh-2rem)] w-full max-w-md flex-col overflow-hidden rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark">
    <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>

    <header class="border-b border-white/15 bg-[#111111] px-5 pt-5 pb-4">
      <div class="flex items-center gap-2.5">
        <span class="inline-block size-2.5 shrink-0 bg-nv-primary" aria-hidden="true"></span>
        <span class="text-xs font-bold uppercase tracking-wider text-nv-primary">
          Saison-Simulation
        </span>
      </div>
      <h2 id="login-modal-title" class="mt-1.5 text-xl font-bold text-nv-on-dark">
        {mode === "login" ? "Anmelden" : "Neuen Benutzer anlegen"}
      </h2>
      <p class="mt-1 text-xs leading-relaxed text-nv-ash">
        {#if COLLECTIBLE_CARDS_ENABLED}
          Jedes Benutzerkonto besitzt eine eigene Datenbank, eigene Sammelkarten &amp; Achievements
          sowie getrennte Speicherstände.
        {:else}
          Jedes Benutzerkonto besitzt eine eigene Datenbank sowie getrennte Speicherstände.
        {/if}
      </p>
    </header>

    <div class="scroll-y p-5">
      <!-- Modus-Umschalter -->
      <div
        class="mb-5 grid grid-cols-2 gap-1 rounded-[2px] border border-white/15 bg-[#0d0d0d] p-1"
        role="tablist"
        aria-label="Anmelde-Modus">
        <button
          type="button"
          role="tab"
          aria-selected={mode === "login"}
          data-testid="login-tab-signin"
          disabled={busy}
          class="touch rounded-[2px] px-3 py-2 text-xs font-bold transition-colors {mode === 'login'
            ? 'bg-nv-primary text-nv-on-primary'
            : 'bg-transparent text-nv-ash hover:bg-[#1a1a1a] hover:text-nv-on-dark'}"
          onclick={() => switchMode("login")}>
          Anmelden
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={mode === "register"}
          data-testid="login-tab-register"
          disabled={busy}
          class="touch rounded-[2px] px-3 py-2 text-xs font-bold transition-colors {mode === 'register'
            ? 'bg-nv-primary text-nv-on-primary'
            : 'bg-transparent text-nv-ash hover:bg-[#1a1a1a] hover:text-nv-on-dark'}"
          onclick={() => switchMode("register")}>
          Neuer Benutzer
        </button>
      </div>

      <form class="space-y-4" onsubmit={handleSubmit} novalidate>
        <div class="space-y-1.5">
          <label for="login-username-input" class="block text-xs font-bold uppercase tracking-wider text-nv-ash">
            Benutzername
          </label>
          <input
            id="login-username-input"
            bind:this={usernameInputEl}
            type="text"
            class="nv-field w-full"
            data-testid="login-username"
            autocomplete="username"
            autocapitalize="none"
            spellcheck="false"
            placeholder={mode === "login" ? "z. B. admin" : "z. B. spieler2"}
            bind:value={username}
            disabled={busy}
            required />
          {#if mode === "register"}
            <p class="text-[11px] text-nv-ash">
              2–32 Zeichen: Buchstaben (A–Z), Ziffern (0–9), Unterstrich (_) oder Bindestrich (-).
            </p>
          {/if}
        </div>

        <div class="space-y-1.5">
          <label for="login-password-input" class="block text-xs font-bold uppercase tracking-wider text-nv-ash">
            Passwort
          </label>
          <div class="flex items-stretch gap-1.5">
            <input
              id="login-password-input"
              type={showPassword ? "text" : "password"}
              class="nv-field min-w-0 flex-1"
              data-testid="login-password"
              autocomplete={mode === "login" ? "current-password" : "new-password"}
              placeholder="Passwort eingeben"
              bind:value={password}
              disabled={busy}
              required />
            <button
              type="button"
              class="nv-btn-neutral shrink-0 px-3 text-xs"
              data-testid="login-toggle-password"
              aria-label={showPassword ? "Passwort verbergen" : "Passwort anzeigen"}
              disabled={busy}
              onclick={() => (showPassword = !showPassword)}>
              {showPassword ? "Verbergen" : "Anzeigen"}
            </button>
          </div>
        </div>

        {#if mode === "register"}
          <div class="space-y-1.5">
            <label
              for="login-password-confirm-input"
              class="block text-xs font-bold uppercase tracking-wider text-nv-ash">
              Passwort wiederholen
            </label>
            <div class="flex items-stretch gap-1.5">
              <input
                id="login-password-confirm-input"
                type={showPasswordConfirm ? "text" : "password"}
                class="nv-field min-w-0 flex-1"
                data-testid="login-password-confirm"
                autocomplete="new-password"
                placeholder="Passwort erneut eingeben"
                bind:value={passwordConfirm}
                disabled={busy}
                required />
              <button
                type="button"
                class="nv-btn-neutral shrink-0 px-3 text-xs"
                aria-label={showPasswordConfirm ? "Passwort verbergen" : "Passwort anzeigen"}
                disabled={busy}
                onclick={() => (showPasswordConfirm = !showPasswordConfirm)}>
                {showPasswordConfirm ? "Verbergen" : "Anzeigen"}
              </button>
            </div>
          </div>
        {/if}

        {#if errorMessage}
          <p
            role="alert"
            class="rounded-[2px] border border-nv-error bg-nv-error/15 px-3 py-2.5 text-xs font-bold text-nv-on-dark"
            data-testid="login-error">
            {errorMessage}
          </p>
        {/if}

        <button
          type="submit"
          class="nv-btn-primary w-full text-sm"
          data-testid="login-submit"
          disabled={busy}>
          {#if busy}
            {mode === "login" ? "Prüfe Anmeldung …" : "Lege Benutzer an …"}
          {:else}
            {mode === "login" ? "Anmelden" : "Benutzer anlegen & anmelden"}
          {/if}
        </button>
      </form>
    </div>
  </div>
</div>
