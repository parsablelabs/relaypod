import React from "react";
import ReactDOM from "react-dom/client";
import "./ui/styles.css";
import { App } from "./ui/App.js";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
