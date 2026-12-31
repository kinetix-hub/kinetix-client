-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("splitter")

local NEXT = { both = "map", map = "chat", chat = "both" }

window:on("click", "#grows", function()
    state.set("layout.grows", NEXT[state.get("layout.grows")] or "map")
end)
