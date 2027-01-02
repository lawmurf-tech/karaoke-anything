<script lang="ts">
  import { onMount } from 'svelte';
  import { go } from '@/app/router.svelte';
  import { tvs, type Auth } from '@/lib/api';
  import { t } from '@/lib/i18n';
  import { session } from '@/lib/state/session.svelte';
  import Button from '@/lib/ui/Button.svelte';
  import Logo from '@/lib/ui/Logo.svelte';
  import { isLoopback } from '@/pages/room/invite';
  import { given, keepOpen, wait } from './wait';

  let waiting = $state(false),
    code = $state(''),
    offline = $state(false),
    /** Sent here by the host: nothing to press */
    sent = $state(false);
  const end = new AbortController();
  const enter = (a: Auth) => {
    session.signIn(a);
    go('/stage', true);
  };
  onMount(() => {
    const x = given(location.hash);
    if (x) {
      sent = true;
      history.replaceState(history.state, '', location.pathname);
      keepOpen();
      tvs.claim(x).then(
        (a) => (a ? enter(a) : (sent = false)),
        () => (sent = false),
      );
    }
    return () => end.abort();
  });
  /** Browsers only play sound after something was pressed on the page, so this is a button. */
  async function start() {
    if ((session.me && !session.isGuest) || isLoopback(location.hostname))
      return go('/stage', true);
    waiting = true;
    const a = await wait({ code: (c) => (code = c), offline: (x) => (offline = x) }, end.signal);
    if (a) enter(a);
  }
</script>

<main>
  <Logo size={40} />
  {#if sent}<p role="status">{t('common.loading')}</p>
  {:else if waiting}
    <p>{t('stage.tv.page.code')}</p>
    <strong class="num" role="status">{code || '···'}</strong>
    {#if offline}<p class="dim">{t('stage.tv.page.offline')}</p>{/if}
  {:else}
    <h1>{t('stage.tv.page.title')}</h1>
    <p>{t('stage.tv.page.hint')}</p>
    <div {@attach (e: HTMLElement) => e.querySelector('button')?.focus()}>
      <Button variant="primary" onclick={start}>{t('stage.tv.page.go')}</Button>
    </div>
  {/if}
</main>

<style>
  /* Read from the sofa */
  main {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 28px;
    min-height: 100dvh;
    padding: 5vmin;
    text-align: center;
    font-size: clamp(18px, 3.2vmin, 40px);
  }
  h1 {
    font-size: clamp(28px, 6vmin, 76px);
  }
  strong {
    font-size: clamp(88px, 28vmin, 340px);
    line-height: 1;
    letter-spacing: 0.08em;
    /* The spacing after the last digit would move the code off the middle */
    margin-right: -0.08em;
  }
</style>
