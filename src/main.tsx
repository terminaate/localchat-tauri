import { createRoot } from "react-dom/client";
import { App } from "./App";
import "material/styles/base";
import "material/styles/typography";
import "./index.css";

createRoot(document.getElementById("root") as HTMLElement).render(<App />);
