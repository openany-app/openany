<script setup>
/*
 * Einstellungen — dieselbe Seite wie in der Webapp, mit den Kacheln, die ohne
 * Konto Sinn ergeben: Design, Sprache, Start unter Speicher. Dazu
 * die Kacheln, die es nur hier gibt: Matrix und E-Mail-Postfächer (dieses
 * Gerät meldet sich selbst an), Speicher und Abgleich. Das Wichtigste steht
 * oben, das Aussehen unten.
 *
 * Was fehlt, fehlt mit Absicht: Profil, App-Passwörter und Speicherstand
 * gehören zu einem Konto auf einer Instanz und stehen dort, in der Webapp.
 * Den Adressbuch-Tausch (vCard) gibt es nur hier: Das Adressbuch ist
 * verschlüsselt, die Webapp liest es nicht.
 */
import { ref, onMounted, nextTick } from 'vue';
import { useI18n } from 'vue-i18n';
import { Settings as SettingsIcon } from 'lucide-vue-next';
import ModulePage from '@oberflaeche/base/ModulePage.vue';
import ModuleHeader from '@oberflaeche/base/ModuleHeader.vue';
import SettingsDesign from '@oberflaeche/einstellungen/SettingsDesign.vue';
import SettingsLanguage from '@oberflaeche/einstellungen/SettingsLanguage.vue';
import AbgleichKachel from '../einstellungen/AbgleichKachel.vue';
import NahKachel from '../einstellungen/NahKachel.vue';
import SpeicherKachel from '../einstellungen/SpeicherKachel.vue';
import SicherungKachel from '../einstellungen/SicherungKachel.vue';
import AktualisierungKachel from '../einstellungen/AktualisierungKachel.vue';
import SignalKachel from '../einstellungen/SignalKachel.vue';
import PostfachKachel from '../einstellungen/PostfachKachel.vue';
import MatrixKachel from '../einstellungen/MatrixKachel.vue';
import BlockierteKachel from '../einstellungen/BlockierteKachel.vue';
import AdressbuchKachel from '../einstellungen/AdressbuchKachel.vue';
import KalenderKachel from '../einstellungen/KalenderKachel.vue';
import FotosAutomatischKachel from '../einstellungen/FotosAutomatischKachel.vue';
import BriefKachel from '../einstellungen/BriefKachel.vue';
import NachrichtenschluesselKachel from '../einstellungen/NachrichtenschluesselKachel.vue';
import MeldungenKachel from '../einstellungen/MeldungenKachel.vue';
import SicherheitsnummernKachel from '../einstellungen/SicherheitsnummernKachel.vue';
import EinstellungenVerzeichnis from '../einstellungen/EinstellungenVerzeichnis.vue';
import NeueVersionKachel from '../einstellungen/NeueVersionKachel.vue';

// start: `{ abschnitt }` -- gleich zu dieser Gruppe (etwa `nachrichten`,
// vom Knopf im Kopf der Nachrichten).
const props = defineProps({ lage: { type: Object, default: null }, start: { type: Object, default: null } });
const emit = defineEmits(['lage-geaendert', 'start-verbraucht']);

const { t } = useI18n();
// Das Element mit den Gruppen -- das Verzeichnis liest daraus, was da ist.
const gruppenWurzel = ref(null);

/*
 * ZUM ABSCHNITT SPRINGEN. Eine Gruppe steht erst da, wenn eine ihrer Kacheln
 * etwas zeigt (`has-[.karte]`), und manche Kacheln laden erst -- also kurz
 * warten, bis sie sichtbar ist.
 */
onMounted(async () => {
    const abschnitt = props.start?.abschnitt;
    if (!abschnitt) return;
    emit('start-verbraucht');
    await nextTick();
    for (let i = 0; i < 20; i += 1) {
        const el = document.getElementById(`einstellungen-${abschnitt}`);
        if (el?.offsetParent) {
            el.scrollIntoView({ block: 'start' });
            return;
        }
        await new Promise((r) => setTimeout(r, 100));
    }
});
</script>

<template>
  <ModulePage>
    <ModuleHeader :icon="SettingsIcon">
      <span class="flex-1 min-w-0 text-sm sm:text-base font-extrabold text-schrift tracking-tight truncate">
        {{ t('settings.settings.title') }}
      </span>
    </ModuleHeader>

    <!-- Eine Gruppe, deren Kacheln alle nichts zeigen (die Aktualisierung unter
         Android), blendet sich mit ihrer Überschrift aus. -->
    <!-- Ganz oben, und nur wenn es eine gibt: die neue Version. -->
    <div class="randlos-stapel mb-6 empty:hidden"><NeueVersionKachel /></div>

    <div class="randlos-stapel grid grid-cols-1 lg:grid-cols-[18rem_1fr] gap-6 items-start">
    <EinstellungenVerzeichnis :wurzel="gruppenWurzel" />
    <div ref="gruppenWurzel" class="space-y-8 min-w-0">
      <section id="einstellungen-abgleich" data-gruppe="abgleich" :data-titel="t('app.einstellungenGruppe.abgleich')" class="hidden has-[.karte]:block scroll-mt-20">
        <h2 class="gruppen-titel mb-3 md:ml-6 lg:ml-8 inline-block px-3 py-1 rounded-full bg-flaeche border border-linie shadow-sm text-xs font-extrabold uppercase tracking-wider text-schrift">{{ t('app.einstellungenGruppe.abgleich') }}</h2>
        <div class="randlos-stapel grid grid-cols-1 lg:grid-cols-2 gap-6">
          <AbgleichKachel :lage="lage" @lage-geaendert="emit('lage-geaendert')" />
          <NachrichtenschluesselKachel class="lg:col-span-2" @lage-geaendert="emit('lage-geaendert')" />
          <NahKachel :lage="lage" @lage-geaendert="emit('lage-geaendert')" />
          <SicherheitsnummernKachel class="lg:col-span-2" />
          <MeldungenKachel />
        </div>
      </section>
      <section id="einstellungen-speicher" data-gruppe="speicher" :data-titel="t('app.einstellungenGruppe.speicher')" class="hidden has-[.karte]:block scroll-mt-20">
        <h2 class="gruppen-titel mb-3 md:ml-6 lg:ml-8 inline-block px-3 py-1 rounded-full bg-flaeche border border-linie shadow-sm text-xs font-extrabold uppercase tracking-wider text-schrift">{{ t('app.einstellungenGruppe.speicher') }}</h2>
        <div class="randlos-stapel grid grid-cols-1 gap-6">
          <SpeicherKachel />
          <SicherungKachel />
          <FotosAutomatischKachel />
        </div>
      </section>
      <section id="einstellungen-nachrichten" data-gruppe="nachrichten" :data-titel="t('app.einstellungenGruppe.nachrichten')" class="hidden has-[.karte]:block scroll-mt-20">
        <h2 class="gruppen-titel mb-3 md:ml-6 lg:ml-8 inline-block px-3 py-1 rounded-full bg-flaeche border border-linie shadow-sm text-xs font-extrabold uppercase tracking-wider text-schrift">{{ t('app.einstellungenGruppe.nachrichten') }}</h2>
        <div class="randlos-stapel grid grid-cols-1 gap-6">
          <SignalKachel />
          <PostfachKachel />
          <MatrixKachel />
          <BlockierteKachel />
        </div>
      </section>
      <section id="einstellungen-adressbuch" data-gruppe="adressbuch" :data-titel="t('app.einstellungenGruppe.adressbuch')" class="hidden has-[.karte]:block scroll-mt-20">
        <h2 class="gruppen-titel mb-3 md:ml-6 lg:ml-8 inline-block px-3 py-1 rounded-full bg-flaeche border border-linie shadow-sm text-xs font-extrabold uppercase tracking-wider text-schrift">{{ t('app.einstellungenGruppe.adressbuch') }}</h2>
        <div class="randlos-stapel grid grid-cols-1 gap-6">
          <KalenderKachel />
          <AdressbuchKachel />
          <BriefKachel />
        </div>
      </section>
      <section id="einstellungen-ansicht" data-gruppe="ansicht" :data-titel="t('app.einstellungenGruppe.ansicht')" class="hidden has-[.karte]:block scroll-mt-20">
        <h2 class="gruppen-titel mb-3 md:ml-6 lg:ml-8 inline-block px-3 py-1 rounded-full bg-flaeche border border-linie shadow-sm text-xs font-extrabold uppercase tracking-wider text-schrift">{{ t('app.einstellungenGruppe.ansicht') }}</h2>
        <div class="randlos-stapel grid grid-cols-1 gap-6">
          <SettingsDesign />
          <SettingsLanguage />
        </div>
      </section>
      <section id="einstellungen-programm" data-gruppe="programm" :data-titel="t('app.einstellungenGruppe.programm')" class="hidden has-[.karte]:block scroll-mt-20">
        <h2 class="gruppen-titel mb-3 md:ml-6 lg:ml-8 inline-block px-3 py-1 rounded-full bg-flaeche border border-linie shadow-sm text-xs font-extrabold uppercase tracking-wider text-schrift">{{ t('app.einstellungenGruppe.programm') }}</h2>
        <div class="randlos-stapel grid grid-cols-1 gap-6">
          <AktualisierungKachel />
        </div>
      </section>
    </div>
    </div>
  </ModulePage>
</template>
