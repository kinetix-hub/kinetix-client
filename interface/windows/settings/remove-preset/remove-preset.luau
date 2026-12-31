-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("remove-preset")

window:on("click", "#yes", function()
    game.change_hotkeys("remove")
end)

window:on("click", "#no", function()
    window:close()
end)

window:on("cancel", "*", function()
    window:close()
end)
