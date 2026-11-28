import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";
import { installNativeFeel } from "./lib/native";

installNativeFeel();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
