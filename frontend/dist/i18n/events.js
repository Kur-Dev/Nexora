window.NEXORA_I18N = window.NEXORA_I18N || {};
window.NEXORA_I18N.dicts = window.NEXORA_I18N.dicts || {};

(() => {
    const STAGE_KEY_MAP = {
        "Generando GIF optimizado": "stageGeneratingGif",
        "Generating optimized GIF": "stageGeneratingGif",
        "Extrayendo audio MP3": "stageExtractingMp3",
        "Extracting MP3 audio": "stageExtractingMp3"
    };

    let currentLang = "en";

    function setLanguage(code) {
        const dicts = window.NEXORA_I18N.dicts || {};
        currentLang = dicts[code] ? code : "en";
        return currentLang;
    }

    function getLanguage() {
        return currentLang;
    }

    function t(key, vars = {}) {
        const dicts = window.NEXORA_I18N.dicts || {};
        const active = dicts[currentLang] || {};
        const fallback = dicts.en || {};
        let template = Object.prototype.hasOwnProperty.call(active, key)
            ? active[key]
            : (Object.prototype.hasOwnProperty.call(fallback, key) ? fallback[key] : key);

        for (const [k, v] of Object.entries(vars)) {
            template = String(template).replaceAll(`{${k}}`, String(v));
        }
        return template;
    }

    function translateStage(stage) {
        if (!stage) return stage;
        const mappedKey = STAGE_KEY_MAP[stage];
        return mappedKey ? t(mappedKey) : stage;
    }

    function localizeEventPayload(evPayload) {
        if (!evPayload || typeof evPayload !== "object") return evPayload;
        const copy = { ...evPayload };
        if (copy.payload && typeof copy.payload === "object") {
            const inner = { ...copy.payload };
            if (typeof inner.stage === "string") {
                inner.stage = translateStage(inner.stage);
            }
            copy.payload = inner;
        }
        return copy;
    }

    window.NEXORA_I18N.STAGE_KEY_MAP = STAGE_KEY_MAP;
    window.NEXORA_I18N.setLanguage = setLanguage;
    window.NEXORA_I18N.getLanguage = getLanguage;
    window.NEXORA_I18N.t = t;
    window.NEXORA_I18N.translateStage = translateStage;
    window.NEXORA_I18N.localizeEventPayload = localizeEventPayload;
})();
