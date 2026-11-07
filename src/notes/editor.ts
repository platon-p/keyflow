// The note editor's setup, shared by the Notes window (editable) and the Manage Notes preview
// (read-only): Tiptap with markdown in and out (@tiptap/markdown).
import { Extension, InputRule, type Extensions } from "@tiptap/core";
import { TaskItem, TaskList } from "@tiptap/extension-list";
import { Placeholder } from "@tiptap/extensions";
import { Markdown } from "@tiptap/markdown";
import StarterKit from "@tiptap/starter-kit";

/**
 * `- [ ] ` (or `- [x] `): typing `- ` already made a bullet item, so `[ ] ` at its start turns that
 * item into a task instead of nesting a task list in it. Elsewhere TaskItem's own rule applies.
 */
const Task = TaskItem.extend({
  addInputRules() {
    return [
      new InputRule({
        find: /^\s*\[([ x])?\]\s$/,
        handler: ({ state, range, match, chain }) => {
          const { $from } = state.selection;
          const inBulletItem =
            $from.depth >= 3 &&
            $from.node(-1).type.name === "listItem" &&
            $from.node(-2).type.name === "bulletList";
          if (!inBulletItem) return null;
          chain()
            .deleteRange(range)
            .liftListItem("listItem")
            .toggleTaskList()
            .updateAttributes("taskItem", { checked: match[1] === "x" })
            .run();
        },
      }),
      ...(this.parent?.() ?? []),
    ];
  },
});

/** ⌘⇧X toggles strikethrough (Tiptap's default is ⌘⇧S). */
const StrikeShortcut = Extension.create({
  name: "strikeShortcut",
  addKeyboardShortcuts() {
    return { "Mod-Shift-x": () => this.editor.commands.toggleStrike() };
  },
});

export function noteExtensions(placeholder?: string): Extensions {
  return [
    StarterKit.configure({
      heading: { levels: [1, 2, 3] },
      // Markdown has no underline.
      underline: false,
      link: { openOnClick: false, autolink: true },
    }),
    TaskList,
    Task.configure({ nested: true }),
    StrikeShortcut,
    Placeholder.configure({
      placeholder: ({ node }) =>
        node.type.name === "heading" ? `Heading ${node.attrs.level}` : (placeholder ?? ""),
    }),
    Markdown,
  ];
}
