import React from "react";
import ReactDOM from "react-dom/client";
import { NotesWindow } from "./NotesWindow";
import "../styles.css";
import "./notes.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <NotesWindow />
  </React.StrictMode>,
);
