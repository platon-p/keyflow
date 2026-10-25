import React from "react";
import ReactDOM from "react-dom/client";
import { Toast } from "./Toast";
import "../styles.css";
import "./toast.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Toast />
  </React.StrictMode>,
);
