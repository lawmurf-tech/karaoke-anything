<!-- Corrects who sings which line of a song, for every time it is sung. Saved when it is closed. -->
<script lang="ts">
  import { api, type SingerSlot } from '@/lib/api';
  import { errorText } from '@/lib/api/error';
  import { t } from '@/lib/i18n';
  import { toast } from '@/lib/state/toast.svelte';
  import { EACH, reassign } from '@/lib/take/plan';
  import Assign from './Assign.svelte';

  let {
    open = $bindable(false),
    song,
    singers,
    onsaved,
  }: {
    open?: boolean;
    song: { id: string; title: string; parts?: number };
    /** Who is about to sing it, if somebody is */
    singers?: SingerSlot[];
    onsaved?: () => void;
  } = $props();
  let plan = $state('');
  const slots = $derived<SingerSlot[]>(
    EACH.slice(0, Math.max(2, song.parts ?? 1)).map(
      (part) => singers?.find((s) => s.part === part) ?? ({ part } as SingerSlot),
    ),
  );
  async function save(id: string, want: string) {
    try {
      const { data, tag } = await api.chartAt(id),
        next = reassign(data, want);
      if (next === data) return;
      await api.saveChart(id, next, tag);
      toast(t('editor.saved'));
      onsaved?.();
    } catch (e) {
      toast(errorText(e), 'bad');
    }
  }
  $effect(() => {
    if (open) return;
    if (plan) void save(song.id, plan);
    plan = '';
  });
</script>

<Assign
  bind:open
  id={song.id}
  title={song.title}
  singers={slots}
  {plan}
  fresh
  onchange={(p) => (plan = p)}
/>
