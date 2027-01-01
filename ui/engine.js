// Jediné místo, kde UI mluví s enginem. Až bude engine hotový, vymění se jen tenhle soubor:
// createMockup() si ponechá stejnou podobu a jen místo ukázek zavolá skutečný engine.
//
// Teď je to napodobenina. Vrací data z contract/examples/ a projde stavy
// queued → running → succeeded. S ?demo=error v adrese skončí stavem failed.

const EXAMPLES = new URL('../contract/examples/', import.meta.url)
const STEP_MS = 1200

/** Výsledky jsou ukázky z kontraktu. Skutečný engine tady vrátí false a UI přestane upozorňovat. */
export const IS_SAMPLE = true

export class EngineError extends Error {}

const wait = (ms, signal) =>
  new Promise((resolve, reject) => {
    const timer = setTimeout(resolve, ms)
    signal?.addEventListener(
      'abort',
      () => {
        clearTimeout(timer)
        reject(signal.reason)
      },
      { once: true },
    )
  })

// Cesty v ukázkách jsou relativní k souboru ukázky (contract/README.md).
const absolute = (url, base) => (url === null ? null : new URL(url, base).href)

const loadExample = async (file, requestId, signal) => {
  const url = new URL(file, EXAMPLES)
  let response
  try {
    response = await fetch(url, { signal, cache: 'no-store' })
  } catch (error) {
    if (signal?.aborted) throw error
    throw new EngineError("Couldn't reach the rendering engine. Make sure the studio is served from a local server.")
  }
  if (!response.ok) throw new EngineError(`The rendering engine returned an error (${response.status}).`)
  const result = await response.json()
  return {
    ...result,
    // Ukázky mají pevné requestId, napodobenina vrací to z požadavku.
    requestId,
    imageUrl: absolute(result.imageUrl, url),
    modelUrl: absolute(result.modelUrl, url),
  }
}

/**
 * Pošle požadavek (MockupRequest) a vrátí konečný výsledek (MockupResult).
 * onUpdate dostane každý průběžný stav. Při chybě spojení vyhodí EngineError;
 * chyba vykreslení přijde jako výsledek se stavem failed.
 */
export const createMockup = async (request, { onUpdate, signal } = {}) => {
  const shouldFail = ['error', 'chyba'].includes(new URLSearchParams(location.search).get('demo'))
  const steps = ['result-queued.json', 'result-running.json', shouldFail ? 'result-failed.json' : 'result-succeeded.json']

  let result = null
  for (const [index, file] of steps.entries()) {
    if (index > 0) await wait(STEP_MS, signal)
    result = await loadExample(file, request.requestId, signal)
    onUpdate?.(result)
  }
  return result
}
