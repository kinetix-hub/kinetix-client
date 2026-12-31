-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local death = ui.window("death")

death:on("click", "#ok", client.come_back)
death:on("submit", "*", client.come_back)
death:on("click", "#cancel", client.stay_out)
death:on("cancel", "*", client.stay_out)
