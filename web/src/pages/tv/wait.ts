import { ApiFail, tvs, type Auth, type TvTicket } from '@/lib/api';

/** The ticket that a cast device gets with the address, in the # part so it is not logged. */
export const given = (hash: string): Pick<TvTicket, 'id' | 'secret'> | null => {
  const m = /^#([\w-]+)\.([\da-f]{64})$/.exec(hash);
  return m && { id: m[1], secret: m[2] };
};
type Show = { code: (code: string) => void; offline: (on: boolean) => void };
/**
 * Show a code until someone chooses this screen. TVs pause their browser when they sleep and the
 * server then forgets the code, so a new one is asked for.
 */
export async function wait(show: Show, stop: AbortSignal, every = 2000): Promise<Auth | null> {
  let ticket: TvTicket | null = null;
  while (!stop.aborted) {
    try {
      if (!ticket) {
        ticket = await tvs.wait();
        show.code(ticket.code);
      }
      const a = await tvs.claim(ticket);
      show.offline(false);
      if (a) return a;
    } catch (e) {
      if (e instanceof ApiFail && e.status === 404) {
        ticket = null;
        continue;
      }
      show.offline(true);
    }
    await new Promise((r) => setTimeout(r, every));
  }
  return null;
}

type Receiver = {
  framework: {
    CastReceiverContext: {
      getInstance(): { start(o: { disableIdleTimeout: boolean; skipPlayersLoad: boolean }): void };
    };
  };
};
/**
 * A cast device closes pages that do not report to it after some minutes. Only Google's script can
 * do that, so it is loaded there and nowhere else.
 */
export function keepOpen(agent = navigator.userAgent) {
  if (!agent.includes('CrKey')) return;
  const s = document.createElement('script');
  s.src = 'https://www.gstatic.com/cast/sdk/libs/caf_receiver/v3/cast_receiver_framework.js';
  s.onload = () => {
    try {
      (
        globalThis as unknown as { cast: Receiver }
      ).cast.framework.CastReceiverContext.getInstance().start({
        disableIdleTimeout: true,
        skipPlayersLoad: true,
      });
    } catch (e) {
      console.warn('[tv]', e);
    }
  };
  document.head.append(s);
}
