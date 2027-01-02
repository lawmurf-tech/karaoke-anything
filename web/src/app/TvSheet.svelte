<script lang="ts">
  import { Cast, Tv as TvIcon } from '@lucide/svelte';
  import { untrack } from 'svelte';
  import { t } from '@/lib/i18n';
  import { session } from '@/lib/state/session.svelte';
  import Button from '@/lib/ui/Button.svelte';
  import Sheet from '@/lib/ui/Sheet.svelte';
  import { isLoopback } from '@/pages/room/invite';
  import { screens, tvAddress } from './screens.svelte';
  import { canPresent, tv } from './tv.svelte';
  let { open = $bindable(false) }: { open?: boolean } = $props();
  const may = $derived(!!session.me && !session.isGuest),
    address = $derived(tvAddress(session.info?.urls ?? [], location, isLoopback)),
    /** The browser has a menu of its own for this */
    menu = /\bChrome\//.test(navigator.userAgent) && !/Mobile/.test(navigator.userAgent);
  $effect(() => {
    if (open && may) return untrack(() => screens.watch());
  });
</script>

<Sheet bind:open title={t('stage.tv.title')}>
  <div class="tv">
    <p>{t('stage.tv.why')}</p>
    {#if !may}
      <p class="dim">{t('stage.tv.sign_in')}</p>
      <Button href="/login" variant="primary">{t('common.sign_in')}</Button>
    {:else}
      {#if screens.list?.length}<ul>
          {#each screens.list as x (x.id)}<li>
              <Button
                wide
                variant={x.on ? 'primary' : 'soft'}
                busy={screens.busy === x.id}
                disabled={!!screens.busy}
                onclick={async () => {
                  const on = x.on;
                  if ((await screens.pick(x)) && !on) open = false;
                }}
              >
                <TvIcon size={20} /><span class="cut">{x.name || t('stage.tv.screen')}</span>
                {#if x.code}<span class="num">{t('stage.tv.code', { code: x.code })}</span>{/if}
                {#if x.on}<span>{t('stage.tv.end')}</span>{/if}
              </Button>
            </li>{/each}
        </ul>{/if}
      <p class="dim" role="status">
        {screens.busy
          ? t('stage.tv.starting')
          : screens.error
            ? screens.error
            : !screens.list
              ? t('stage.tv.looking')
              : screens.list.length
                ? ''
                : t('stage.tv.empty')}
      </p>
      <h3>{t('stage.tv.other')}</h3>
      {#if address}
        <p>{t('stage.tv.address')}</p>
        <code>{address}</code>
      {:else}<p>{t('stage.tv.lan_off')}</p>{/if}
      {#if session.info?.native_audio}<p>{t('stage.tv.sound_host')}</p>{:else}<p class="dim">
          {t('stage.tv.mics')}
        </p>{/if}
    {/if}
    {#if canPresent(location)}
      <h3>{t('stage.tv.chrome')}</h3>
      {#if tv.on}
        <p>{t('stage.tv.on')}</p>
        <Button wide onclick={() => tv.stop()}>{t('stage.tv.stop')}</Button>
      {:else}<Button
          wide
          busy={tv.busy}
          onclick={async () => {
            if (await tv.start()) open = false;
          }}
        >
          <Cast size={20} />{t('stage.tv.go')}
        </Button>{/if}
    {/if}
    {#if menu}
      <h3>{t('stage.tv.menu')}</h3>
      <ol>
        <li>{t('stage.tv.step_stage')}</li>
        <li>{t('stage.tv.step_menu')}</li>
        <li>{t('stage.tv.step_pick')}</li>
      </ol>
    {/if}
  </div>
</Sheet>

<style>
  .tv,
  ul {
    display: grid;
    gap: 14px;
  }
  ul {
    gap: 8px;
  }
  h3 {
    margin-top: 14px;
  }
  code {
    padding: 14px 16px;
    border-radius: 12px;
    background: var(--fill);
    font:
      600 var(--t-lg)/1.4 Consolas,
      ui-monospace,
      monospace;
    overflow-wrap: anywhere;
    user-select: all;
  }
  ol {
    display: grid;
    gap: 8px;
    padding-left: 1.4em;
    list-style: decimal;
  }
</style>
