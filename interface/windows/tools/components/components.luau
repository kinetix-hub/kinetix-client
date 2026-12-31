-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local components = ui.window("components")

components:on("change", "select", function()
    client.set_language(state.get("options.language"))
end)

-- A menu, as the ones that items and creatures have.
components:on("right-click", "frame", function()
    ui.menu({
        { id = "one", text = "One", shortcut = "Ctrl+1" },
        { id = "two", text = "Two", checked = true },
        "-",
        { id = "three", text = "Three", disabled = true },
    }, function(id)
        state.set("examples.choice", id)
    end)
end)

-- Panels to carry, fold and make higher.
for _, name in { "first-panel", "second-panel", "third-panel" } do
    components:on("click", "#" .. name, function()
        ui.open(name)
    end)
end
