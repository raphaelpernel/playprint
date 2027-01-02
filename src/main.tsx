import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Closing } from "./closing/Closing";
import { followTheme } from "./theme";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/shell.css";
import "./styles/overview.css";
import "./styles/ui.css";
import "./styles/games.css";
import "./styles/game.css";
import "./styles/settings.css";
import "./styles/first.css";
import "./styles/update.css";
import "./styles/share.css";
import "./styles/rewind.css";

followTheme();
const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
      <Closing />
    </StrictMode>,
  );
}
