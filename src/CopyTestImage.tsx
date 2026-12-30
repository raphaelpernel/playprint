import { useState } from "react";
import { copyTestImage } from "./api";
import { drawTestImage } from "./testImage";

export function CopyTestImage() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [copied, setCopied] = useState(false);

  async function copy() {
    setBusy(true);
    setError("");
    setCopied(false);
    try {
      await copyTestImage(await drawTestImage());
      setCopied(true);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section aria-labelledby="image">
      <h2 id="image">Image de test</h2>
      <button type="button" onClick={() => void copy()} disabled={busy}>
        Copier l’image de test
      </button>
      <p className="error" role="alert">
        {error}
      </p>
      <p className="done" role="status">
        {copied && "Image copiée · Colle-la dans Discord avec Ctrl+V"}
      </p>
    </section>
  );
}
