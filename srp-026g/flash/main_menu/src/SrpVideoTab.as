package
{
    import flash.display.DisplayObject;
    import flash.display.MovieClip;
    import scaleform.clik.controls.ToolTip;
    import survarium.menu.Settings;

    // srp's rows of the Graphics tab's left column: the Renderer list and its
    // Vulkan options' button under Monitor (Settings' SrpRendererChoice; finish
    // places them). The field of view is the Gameplay tab's (SrpFieldOfView):
    // the video options' own option 7 names no variable, and Settings binds
    // no control to it.
    //
    // To make room, the rows under Monitor move down two of its steps (the
    // Renderer's and the Vulkan options' button's rows) and the note's room (kept
    // whether it shows or not: the rows never move with it). The Frame rate limit
    // list (SrpFrameLimit) is a row under Vertical sync, at Antialiasing's place less
    // the room a checkbox row leaves under its box; Antialiasing a list step under
    // it, Gamma where Texture filtering was (that row is not shown: finish). The preset panel stays where it was with the FOV slider under gamma (that
    // row's room is the Vulkan options' now), its two buttons side by side in it.
    public class SrpVideoTab
    {
        public static const VIDEO_FRAME:int = 3;
        // The preset panel's top under the timeline's: a slider's row under
        // gamma, the Renderer's row and the note's room.
        private static const ROW:Number = 50;
        // Between the two preset buttons, side by side.
        private static const GAP:Number = 8;
        // The room under Vertical sync's box the frame rate limit takes (its row's 41 against its box's 26, less a
        // list gap).
        private static const LIMIT_UP:Number = 7;
        // The quality rows' step (SrpDistanceDetail's), Texture filtering's under Antialiasing.
        private static const PICKER_STEP:Number = 30;

        // The timeline recreates frame 3 children on each visit; move each
        // set once.
        private static var moved:DisplayObject;
        // Monitor's step to the row under it, read from the set before it moved.
        private static var step:Number = 0;
        // The frame rate limit's row, in the tab's coordinates.
        private static var limitY:Number = 0;
        // How far the rows under the Renderer list move: the Vulkan options'
        // row, its own and the note's room.
        private static function get shift():Number
        {
            return 2 * step + SrpRendererChoice.NOTE_ROOM;
        }

        // Rows of options 0.26g reads nowhere, whose every value draws the same picture
        // (docs/notes/graphics-options.md): not shown. Their native options stay (a preset still sets them, a
        // saved value is kept); none changes anything.
        public static const UNREAD:Array = ["_filtering", "_texture_q", "_geometry_q", "_decorations"];

        // The rows whose hints follow the two checkboxes' in root.srp_hud_texts, in its order (patch 83's
        // TEXTS): the tab's own controls by name, then the Renderer list and the Performance readout box.
        public static const HINTED:Array = ["_fscr_resolution", "_fullscreen", "_antialias", "_overall_graphics",
            "_shadow_q", "_lighting_q", "_water_q", "_post_process",
            "_ao_q", "_particples_q", "_motion_blur", "_distance_detail"];

        // Each row's hint: what it does, "+" what a higher value gives, "-" what it costs (the game's tip,
        // as the Vulkan options': SrpRendererChoice.hint).
        public static function hints(content:MovieClip, renderer:ToolTip, readout:ToolTip, texts:Array):void
        {
            var controls:Array = [];
            for each (var name:String in HINTED)
            {
                controls.push(content[name]);
            }
            controls.push(renderer, readout);
            for (var i:int = 0; i < controls.length && i < texts.length; i++)
            {
                if (controls[i] is ToolTip)
                {
                    SrpRendererChoice.hint(controls[i], texts[i]);
                }
            }
        }

        // `renderer`: the Renderer list and the Vulkan options (Settings shows
        // them on this frame once the exe has answered).
        public static function finish(settings:Settings, renderer:SrpRendererChoice):void
        {
            var content:MovieClip = settings.settings_content;
            if (content == null || content.currentFrame != VIDEO_FRAME)
            {
                return;
            }
            var tabs:Object = content;
            var gamma:DisplayObject = tabs.slider_gamma;
            var monitor:DisplayObject = tabs._select_monitor;
            var resolution:DisplayObject = tabs._fscr_resolution;
            var optimal:DisplayObject = tabs.button_optimal_video;
            var standard:DisplayObject = tabs.button_default_video;
            var panel:DisplayObject = tabs.bottomContainer;
            if (gamma == null || monitor == null || resolution == null || optimal == null || standard == null || panel == null)
            {
                return;
            }
            var antialias:DisplayObject = tabs._antialias;
            var filtering:DisplayObject = tabs._filtering;
            if (antialias == null || filtering == null)
            {
                return;
            }
            var rows:Array = [resolution, tabs._fullscreen, tabs._vsync, antialias, filtering, gamma];
            if (optimal != moved)
            {
                moved = optimal;
                step = resolution.y - monitor.y;
                var listStep:Number = filtering.y - antialias.y;
                limitY = antialias.y + shift - LIMIT_UP;
                for each (var row:DisplayObject in rows)
                {
                    if (row == antialias)
                    {
                        row.y = limitY + listStep;
                    }
                    else if (row == filtering)
                    {
                        row.y += shift + PICKER_STEP - LIMIT_UP;
                    }
                    else if (row == gamma)
                    {
                        // a picker's step higher than it was, into Texture filtering's room: that row is not
                        // shown (below)
                        row.y += shift - LIMIT_UP;
                    }
                    else if (row != null)
                    {
                        row.y += shift;
                    }
                }
                var band:Number = ROW + step + SrpRendererChoice.NOTE_ROOM;
                panel.y += band;
                panel.height -= band;
                var width:Number = (optimal.width - GAP) / 2;
                optimal.width = standard.width = width;
                standard.x = optimal.x + width + GAP;
                optimal.y = standard.y = panel.y + (panel.height - optimal.height) / 2;
            }
            // Texture filtering (r_max_anisotropic) is not offered: 0.26g reads it nowhere, every texture is
            // filtered 8x whatever it says (register_samplers 0x157730, docs/notes/graphics-options.md). The
            // native option stays (its saved value is kept, and changes nothing).
            filtering.visible = UNREAD.indexOf(filtering.name) < 0;
            rows.splice(4, 1);
            rows.splice(3, 0, renderer.limit.menu);
            renderer.layout(monitor, monitor.y + step, step, rows, optimal, limitY);
        }
    }
}
