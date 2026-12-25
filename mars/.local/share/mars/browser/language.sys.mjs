// The browser speaks the system's language, which an empty intl.locale.requested asks for. That
// is enough in a browser that carries its languages (Zen, Waterfox, LibreWolf). Firefox carries
// English only, so the language's pack is fetched from Mozilla once, and again for each new
// version of the browser: a pack fits one version, and the browser switches an older one off
// and is English until the new one is in. A browser that carries languages gets no pack for
// one it lacks: Mozilla's packs are Firefox's, and leave what Zen added in English.
//
// Left alone: a language already set (in the browser's own settings, by a policy, by an
// administrator), a pack Mars didn't add, and Mars's own once it was switched off or taken out.
// Mars's goes when the system's language changes.

const { AddonManager } = ChromeUtils.importESModule(
  "resource://gre/modules/AddonManager.sys.mjs"
);

const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, {
  AddonRepository: "resource://gre/modules/addons/AddonRepository.sys.mjs",
});

const SET_LANGUAGE = "intl.locale.requested";
// {system, version, pack}: the system's language, the browser's version a pack was last looked
// for (none while that is still to be done) and the id of the pack Mars added
const LAST_LOOK = "mars.language.last_look";
// it fetches the pack itself at every start, and two installs of one pack both fail
const FETCHES_ITS_OWN = Services.appinfo.name === "Floorp";

function sameLanguage(one, other) {
  return new Intl.Locale(one).language === new Intl.Locale(other).language;
}

function setDefaultLanguage(locale) {
  Services.prefs.getDefaultBranch("").setStringPref(SET_LANGUAGE, locale);
}

function rememberLook(look) {
  Services.prefs.setStringPref(LAST_LOOK, JSON.stringify(look));
}

async function removePackOf(look) {
  const pack = look?.pack && (await AddonManager.getAddonByID(look.pack));
  await pack?.uninstall();
}

// Matched the way the browser picks the language it shows, which knows that Hong Kong reads
// Taiwan's Chinese.
async function packFor(system) {
  const packs = await lazy.AddonRepository.getAvailableLangpacks();
  if (!packs.length) {
    throw new Error("Mozilla has no language packs for this version of the browser yet");
  }
  const [closest] = Services.locale.negotiateLanguages(
    [system],
    packs.map(pack => pack.target_locale),
    "",
    Services.locale.langNegStrategyLookup
  );
  return packs.find(pack => pack.target_locale === closest);
}

// An open window changes its language at once, but not well between left-to-right and
// right-to-left (the browser's own settings ask for a restart there), so that waits for the
// next start.
async function install({ id, url, hash, version, target_locale }) {
  const mirrored = Services.intl.getScriptDirection(target_locale) === "rtl";
  if (mirrored !== Services.locale.isAppLocaleRTL) {
    setDefaultLanguage(Services.locale.appLocaleAsBCP47);
  }
  const download = await AddonManager.getInstallForURL(url, { id, hash, version, type: "locale" });
  await download.install();
}

async function needsPack(system, last) {
  const carriesLanguages = Services.locale.packagedLocales.length > 1;
  if (carriesLanguages || FETCHES_ITS_OWN || Services.appinfo.inSafeMode) {
    return false;
  }
  if (!last) {
    return !sameLanguage(Services.locale.appLocaleAsBCP47, system);
  }
  if (last.system !== system || !last.version) {
    return true;
  }
  const takenOut = last.pack && !(await AddonManager.getAddonByID(last.pack));
  return last.version !== Services.appinfo.version && !takenOut;
}

// Whatever fails, a missing connection included, is tried again at the next start.
async function changePack(system, last) {
  let look = last;
  if (look?.system !== system) {
    await removePackOf(look);
    look = { system };
    rememberLook(look);
  }
  const pack = await packFor(system);
  const present = pack && (await AddonManager.getAddonByID(pack.id));
  if (pack && !present) {
    look = { system, pack: pack.id };
    rememberLook(look);
  }
  const outdated = pack && present?.version !== pack.version && !present?.userDisabled;
  if (outdated && look.pack === pack.id) {
    await install(pack);
  }
  rememberLook({ ...look, version: Services.appinfo.version });
}

// Before the first window is made, so that it is in the right language from the start.
export function askForSystemLanguage() {
  if (Services.prefs.getStringPref(SET_LANGUAGE, null) === null) {
    setDefaultLanguage("");
  }
}

export async function followSystemLanguage() {
  if (Services.prefs.getStringPref(SET_LANGUAGE) !== "") {
    return;
  }
  const system = Services.locale.requestedLocales[0];
  const last = JSON.parse(Services.prefs.getStringPref(LAST_LOOK, "null"));
  if (Services.locale.packagedLocales.some(locale => sameLanguage(locale, system))) {
    if (last) {
      await removePackOf(last);
      Services.prefs.clearUserPref(LAST_LOOK);
    }
    return;
  }
  if (await needsPack(system, last)) {
    await changePack(system, last);
  }
}
