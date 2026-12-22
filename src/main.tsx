import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./i18n";
import "./theme/tokens.css";
import "./theme/global.css";

function renderApp(): void {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );
}

// Development builds only: `?demo=1` fills the stores with sample data so the
// populated screens can be reviewed (`offline`, `faceAuth` and `login` show
// other states; `&lang=zh-TW` switches language). The whole branch, including
// the demo module, is removed from production builds.
const demoMode = import.meta.env.DEV ? new URLSearchParams(window.location.search).get("demo") : null;

if (import.meta.env.DEV && demoMode !== null) {
  void import("./dev/demo").then((demo) => demo.seedDemo(demoMode)).then(renderApp);
} else {
  renderApp();
}
