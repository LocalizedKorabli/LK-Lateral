<script lang="ts">
  import HomeTab from "$lib/HomeTab.svelte";
  import SettingsTab from "$lib/SettingsTab.svelte";
  import AboutTab from "$lib/AboutTab.svelte";
  import { getTranslation, LANGUAGE_DISPLAY, type Language } from "$lib/i18n";
  import { invoke } from "@tauri-apps/api/core";

  let ready = $state(false);
  let updating = $state(false);
  let installing = $state(false);
  let activeTab: number = $state(0);
  let lang: Language = $state('zh_CN');
  let theme: 'light' | 'dark' = $state('light');

  let gLgcPath: string = $state('');
  let gMostPath: string = $state('');
  let gLgcRunning: boolean = $state(false);
  let gMostRunning: boolean = $state(false);

  let saving = $state(false);

  function t(keyStr: string): string {
    return getTranslation(keyStr, lang);
  }

  async function checkRunning() {
    if (gLgcPath) gLgcRunning = await invoke<boolean>('is_app_running', { installPath: gLgcPath });
    if (gMostPath) gMostRunning = await invoke<boolean>('is_app_running', { installPath: gMostPath });
  }

  let runningPollTimer: ReturnType<typeof setInterval> | null = null;
  $effect(() => {
    checkRunning();
    runningPollTimer = setInterval(checkRunning, 5000);
    return () => { if (runningPollTimer) { clearInterval(runningPollTimer); runningPollTimer = null; } };
  });

  function onPathsChange(lgcPath: string, mostPath: string) {
    gLgcPath = lgcPath;
    gMostPath = mostPath;
  }

  async function onRefreshRunning() {
    await checkRunning();
  }

  function applyWindowTheme(t: 'light' | 'dark') {
    invoke('set_window_theme', { theme: t }).catch(() => {});
  }

  async function loadConfig() {
    try {
      const langCode = await invoke<string>('resolve_initial_language');
      lang = langCode as Language;
      const config = await invoke<{ language: string; theme: string }>('get_app_config');
      if (config.language) {
        lang = config.language as Language;
      }
      if (config.theme === 'dark') {
        theme = 'dark';
      }
    } catch {
      lang = 'en';
    }
  }

  async function savePreference(change: { language: Language } | { theme: 'light' | 'dark' }) {
    saving = true;
    try {
      const config = await invoke<Record<string, unknown>>('get_app_config');
      await invoke('save_app_config', { appConfig: { ...config, ...change } });
      if ('language' in change) lang = change.language;
      else theme = change.theme;
      return true;
    } catch {
      window.alert(t('error.settings_save_failed'));
      return false;
    } finally {
      saving = false;
    }
  }

  function onLangChange(language: Language) {
    return savePreference({ language });
  }

  function onThemeChange(next: 'light' | 'dark') {
    return savePreference({ theme: next });
  }

  $effect(() => {
    document.documentElement.setAttribute('data-theme', theme);
    applyWindowTheme(theme);
  });

  $effect(() => {
    loadConfig().then(() => { ready = true; });
  });
</script>

<div class="flex flex-col h-screen" style="background: var(--bg);">
  <!-- Header -->
  <header class="flex items-center justify-between px-6 pt-5 pb-0 shrink-0">
    <nav class="tabs">
      <button disabled={updating} class="tab" class:tab-active={activeTab === 0} onclick={() => (activeTab = 0)}>
        {t('menu.home')}
      </button>
      <button disabled={updating} class="tab" class:tab-active={activeTab === 1} onclick={() => (activeTab = 1)}>
        {t('menu.settings')}
      </button>
      <button disabled={updating} class="tab" class:tab-active={activeTab === 2} onclick={() => (activeTab = 2)}>
        {t('menu.about')}
      </button>
    </nav>
    <div class="flex items-center gap-1">
      <label class="language-picker btn btn-ghost p-2 relative focus-within:outline-2" title={t('settings.language')}>
        <svg aria-hidden="true" class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="m5 8 6 6M4 14l6-6 2-3M2 5h12M7 2h1m14 20-5-10-5 10M14 18h6"/>
        </svg>
        <select
          class="absolute inset-0 h-full w-full cursor-pointer opacity-0"
          aria-label={t('settings.language')}
          disabled={!ready || saving}
          value={lang}
          onchange={async (event) => {
            const select = event.currentTarget;
            if (!await onLangChange(select.value as Language)) select.value = lang;
          }}
        >
          {#each Object.entries(LANGUAGE_DISPLAY) as [code, name]}
            <option value={code}>{name}</option>
          {/each}
        </select>
      </label>
      <button
        class="btn btn-ghost p-2"
        disabled={!ready || saving}
        onclick={() => onThemeChange(theme === 'dark' ? 'light' : 'dark')}
        title={t('settings.theme')}
        aria-label={t('settings.theme')}
      >
        {#if theme === 'dark'}
          <svg xmlns="http://www.w3.org/2000/svg" class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 3v1m0 16v1m9-9h-1M4 12H3m15.364 6.364l-.707-.707M6.343 6.343l-.707-.707m12.728 0l-.707.707M6.343 17.657l-.707.707M16 12a4 4 0 11-8 0 4 4 0 018 0z" />
          </svg>
        {:else}
          <svg xmlns="http://www.w3.org/2000/svg" class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20.354 15.354A9 9 0 018.646 3.646 9.003 9.003 0 0012 21a9.003 9.003 0 008.354-5.646z" />
          </svg>
        {/if}
      </button>
    </div>
  </header>

  <!-- Content -->
  <main class="flex-1 overflow-y-auto p-6">
    <div style="display: {activeTab === 0 ? 'contents' : 'none'}">
      <HomeTab {lang} onInstalling={(busy) => installing = busy} lgcRunning={gLgcRunning} mostRunning={gMostRunning} {onPathsChange} {onRefreshRunning} />
    </div>
    <div style="display: {activeTab === 1 ? 'contents' : 'none'}">
      <SettingsTab {lang} {theme} disabled={!ready || saving} {onLangChange} {onThemeChange} />
    </div>
    <div style="display: {activeTab === 2 ? 'contents' : 'none'}">
      {#if ready}
        <AboutTab {lang} {installing} bind:downloadingUpdate={updating} onDownload={() => activeTab = 2} />
      {/if}
    </div>
  </main>
</div>

<style>
  .language-picker:focus-within {
    color: var(--text);
  }

  .language-picker select {
    color: var(--text);
    background-color: var(--surface);
  }
</style>
