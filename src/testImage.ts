const WIDTH = 1600;
const HEIGHT = 900;

/** Drawn on this PC, with no player data in it. */
export async function drawTestImage(): Promise<Uint8Array> {
  const canvas = document.createElement("canvas");
  canvas.width = WIDTH;
  canvas.height = HEIGHT;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("L'image n'a pas pu être dessinée.");

  context.fillStyle = "#f3f5f7";
  context.fillRect(0, 0, WIDTH, HEIGHT);
  context.strokeStyle = "#2b5f8a";
  context.lineWidth = 6;
  for (let radius = 80; radius <= 320; radius += 40) {
    context.beginPath();
    context.arc(1180, 450, radius, radius / 90, radius / 90 + 5);
    context.stroke();
  }
  context.fillStyle = "#1f2933";
  context.font = "700 92px 'Segoe UI', sans-serif";
  context.fillText("Playprint", 110, 400);
  context.font = "600 56px 'Segoe UI', sans-serif";
  context.fillText("Image de test", 110, 490);
  context.font = "400 34px 'Segoe UI', sans-serif";
  context.fillText("Aucune donnée réelle · 1600 × 900", 110, 556);

  const blob = await new Promise<Blob | null>((resolve) => {
    canvas.toBlob(resolve, "image/png");
  });
  if (!blob) throw new Error("L'image n'a pas pu être créée.");
  return new Uint8Array(await blob.arrayBuffer());
}
