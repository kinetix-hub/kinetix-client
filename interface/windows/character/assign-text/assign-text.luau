-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("assign-text")

for _, name in { "ok", "apply", "cancel" } do
    window:on("click", "#" .. name, function()
        game.assign(name)
    end)
end
