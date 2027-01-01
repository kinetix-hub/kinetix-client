-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("perk-options")

local function leave()
    window:close()
end

window:on("click", ".leave", leave)
window:on("cancel", "*", leave)
