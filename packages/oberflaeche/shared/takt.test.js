import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { regelmaessig } from './takt';

describe('regelmaessig', () => {
    let dokument;
    beforeEach(() => {
        vi.useFakeTimers();
        dokument = Object.assign(new EventTarget(), { visibilityState: 'visible' });
        vi.stubGlobal('document', dokument);
    });
    afterEach(() => {
        vi.useRealTimers();
        vi.unstubAllGlobals();
    });
    const zeigen = (stand) => {
        dokument.visibilityState = stand;
        dokument.dispatchEvent(new Event('visibilitychange'));
    };

    it('läuft verdeckt seltener und beim Zurückkommen sofort', () => {
        const tun = vi.fn();
        regelmaessig(tun, 3000, 30_000);
        vi.advanceTimersByTime(9000);
        expect(tun).toHaveBeenCalledTimes(3);

        zeigen('hidden');
        vi.advanceTimersByTime(29_000);
        expect(tun).toHaveBeenCalledTimes(3);
        vi.advanceTimersByTime(1000);
        expect(tun).toHaveBeenCalledTimes(4);

        zeigen('visible');
        expect(tun).toHaveBeenCalledTimes(5);
        vi.advanceTimersByTime(3000);
        expect(tun).toHaveBeenCalledTimes(6);
    });

    it('ruht verdeckt ohne Angabe und endet auf Wunsch', () => {
        const tun = vi.fn();
        const beenden = regelmaessig(tun, 3000);
        zeigen('hidden');
        vi.advanceTimersByTime(60_000);
        expect(tun).not.toHaveBeenCalled();

        beenden();
        zeigen('visible');
        vi.advanceTimersByTime(60_000);
        expect(tun).not.toHaveBeenCalled();
    });
});
