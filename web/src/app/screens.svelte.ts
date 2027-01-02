import { tvs, type Tv } from '@/lib/api';
import { errorText } from '@/lib/api/error';
import { ApiFail } from '@/lib/api';
import { t } from '@/lib/i18n';
import { toast } from '@/lib/state/toast.svelte';

/** The address to type in on a TV, without what its browser adds by itself. */
export const tvAddress = (
  urls: string[],
  at: Pick<Location, 'hostname' | 'host' | 'protocol'>,
  loopback: (host: string) => boolean,
) => {
  const plain = urls
    .filter((u) => u.startsWith('http:'))
    .map((u) => new URL(u))
    .find((u) => !loopback(u.hostname));
  const host =
    at.protocol === 'http:' && !loopback(at.hostname) ? at.host : plain ? plain.host : null;
  return host && `${host}/tv`;
};

/** TVs found by the host. This works in every browser, because the host does the casting. */
class Screens {
  list = $state.raw<Tv[] | null>(null);
  /** The TV that is being started or stopped */
  busy = $state<string | null>(null);
  error = $state<string | null>(null);
  /** Keep the list up to date while it is shown. */
  watch(every = 1500) {
    let live = true,
      id: ReturnType<typeof setTimeout>;
    const ask = async () => {
      try {
        const x = await tvs.list();
        if (!live) return;
        this.list = x;
        this.error = null;
      } catch (e) {
        if (!live) return;
        this.list ??= [];
        this.error = errorText(e);
      }
      id = setTimeout(ask, every);
    };
    this.list = null;
    void ask();
    return () => {
      live = false;
      clearTimeout(id);
    };
  }
  /** Returns whether the TV now opens the stage, or stopped showing it. */
  async pick(x: Tv): Promise<boolean> {
    if (this.busy) return false;
    this.busy = x.id;
    try {
      await (x.on ? tvs.stop(x.id) : tvs.start(x.id));
      this.list = (this.list ?? [])
        .filter((y) => y.id !== x.id || y.kind === 'cast')
        .map((y) => (y.id === x.id ? { ...y, on: !x.on } : y));
      if (!x.on) toast(t('stage.tv.picked'));
      return true;
    } catch (e) {
      const c = e instanceof ApiFail ? e.code : null;
      toast(
        c === 'offline' || c === 'not_found'
          ? t('stage.tv.none')
          : c === 'source_unavailable'
            ? t('stage.tv.failed')
            : errorText(e),
        'bad',
      );
      return false;
    } finally {
      this.busy = null;
    }
  }
}
export const screens = new Screens();
