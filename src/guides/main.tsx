import React from "react";
import ReactDOM from "react-dom/client";
import { Guides } from "./Guides";
import "./guides.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Guides />
  </React.StrictMode>,
);
