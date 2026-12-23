package
{
    import flash.display.MovieClip;
    import flash.utils.Dictionary;
    import scaleform.clik.controls.ToolTip;
    import scaleform.clik.events.IndexEvent;
    import scaleform.clik.events.ListEvent;

    // The Graphics choices that do nothing unless another row holds some of its choices
    // (docs/notes/graphics-options.md, "A choice that needs another row"), each with the code that
    // decides it. The needed rows' shown values count, pending or saved; nothing here changes a
    // saved choice.
    // - A row that needs another (ROWS) is disabled with its value while the need is unmet; its
    //   explanation (the hint, the Extra effects help column) says what it needs.
    // - Choices of a row that need another row (CHOICES): picking one sets the needed row to its
    //   first choice that serves (a pending change, which Cancel undoes); while one is shown without
    //   it (a saved one, or the needed row changed since) the row is dimmed and its hint says so.
    // The line is root.srp_hud_texts' entry TEXT, "Needs %1$s: %2$s." with the needed row's label
    // and its choices that serve; without it (an older client) nothing here acts.
    public class SrpNeeds
    {
        public static const TEXT:int = 58;
        // The Antialiasing row's places of SMAA T2x and TAA: patch 422 lists Off, SMAA 1x, FXAA, SMAA T2x,
        // TAA, the sharpest picture first (smaa.rs LIST; the menu's index is the place, not the method).
        public static const SMAA_T2X:int = 3;
        public static const TAA:int = 4;
        // A choice not in effect: its row (Vulkan options' arrow while greyed is 0.45).
        public static const DIMMED:Number = 0.5;

        // One need: the row (its timeline name) and the indexes of its choices that serve.
        private static function row(name:String, ... choices):Object
        {
            return {name: name, choices: choices};
        }

        // The dependent (an Extra effects command or a timeline row) and its needs, any one of which
        // serves; the first names the need.
        private static const ROWS:Array = [
            // options::use_ssr (0x3CD460): lighting 2 and above (patch 423 draws in its pass).
            {dependent: "srp_smooth_reflections", needs: [row("_lighting_q", 2)]},
            // stage_ambient_occlusion::execute (0x17D8B6): with Ambient occlusion Off the stage draws nothing, so
            // the map's bake neither (baked_ao.rs).
            {dependent: "srp_baked_ao", needs: [row("_ao_q", 1, 2, 3)]},
            // stage_postprocess::execute: without the TAA flag (TAA, SMAA T2x), post process 0 skips the blur
            // (0x1B2E52, 0x1B2FA1).
            {dependent: "_motion_blur", needs: [row("_post_process", 1, 2, 3), row("_antialias", SMAA_T2X, TAA)]}];

        // render_size.rs: 85% and 67% (its fourth and fifth choices) draw below the window size only
        // while r_antialiasing_method is 2 (TAA); otherwise the window size.
        private static const CHOICES:Array = [
            {list: SrpRendererChoice.RENDER_SCALE, choices: [3, 4], needs: [row("_antialias", TAA)]}];

        private var content:MovieClip;
        private var effects:SrpExtraEffects;
        private var lists:Object;
        private var text:String;
        // Each hinted control's own hint, before a need's line.
        private var hints:Dictionary = new Dictionary(true);

        public function SrpNeeds(content:MovieClip, effects:SrpExtraEffects, lists:Object)
        {
            this.content = content;
            this.effects = effects;
            this.lists = lists;
            for (var name:String in lists)
            {
                lists[name].menu.addEventListener(ListEvent.INDEX_CHANGE, picked);
            }
        }

        public function texts(values:Array):void
        {
            text = values.length > TEXT ? values[TEXT] : null;
            update();
        }

        // A hinted control's hint (SrpVideoTab.hints), with its need's line while unmet.
        public function hint(control:ToolTip, base:String):void
        {
            hints[control] = base;
            SrpRendererChoice.hint(control, base);
        }

        // Each bind of the Graphics tab (SrpVideoTab.finish): its rows are new.
        public function bind():void
        {
            for each (var rule:Object in ROWS.concat(CHOICES))
            {
                for each (var need:Object in rule.needs)
                {
                    var control:Object = content.getChildByName(need.name);
                    if (control) control.addEventListener(IndexEvent.INDEX_CHANGE, changed);
                }
            }
            update();
        }

        private function changed(event:IndexEvent):void
        {
            update();
        }

        // The line of an unmet need, null when one of them serves.
        private function unmet(needs:Array):String
        {
            for each (var need:Object in needs)
            {
                var control:Object = content.getChildByName(need.name);
                if (control == null) return null;
                if (need.choices.indexOf(control.selectedIndex) >= 0) return null;
            }
            var first:Object = content.getChildByName(needs[0].name);
            var names:Array = [];
            for each (var index:int in needs[0].choices)
            {
                var item:Object = first.dataProvider ? first.dataProvider[index] : null;
                if (item != null) names.push(item is String ? item : item.label);
            }
            // split and join: Scaleform's replace takes a string pattern as a RegExp, and "$" in
            // "%1$s" then never matches (the line showed as written; Ruffle replaced it).
            return text.split("%1$s").join(first.label).split("%2$s").join(names.join(" / "));
        }

        public function update():void
        {
            if (text == null || content.currentFrame != SrpVideoTab.VIDEO_FRAME) return;
            var line:String;
            for each (var rule:Object in ROWS)
            {
                line = unmet(rule.needs);
                var control:Object = content.getChildByName(rule.dependent);
                if (control == null) effects.need(rule.dependent, line);
                else needLine(control, line);
            }
            for each (rule in CHOICES)
            {
                var list:Object = lists[rule.list].menu;
                line = rule.choices.indexOf(list.selectedIndex) >= 0 ? unmet(rule.needs) : null;
                list.alpha = line == null ? 1 : DIMMED;
                tip(list, line);
            }
        }

        private function needLine(control:Object, line:String):void
        {
            if (control.enabled != (line == null)) control.enabled = line == null;
            control.alpha = line == null ? 1 : DIMMED;
            tip(control, line);
        }

        private function tip(control:Object, line:String):void
        {
            var base:String = hints[control];
            if (base != null) SrpRendererChoice.hint(ToolTip(control), line == null ? base : base + "\n" + line);
        }

        // A choice picked from the list: its need set, a change of that row for Apply.
        private function picked(event:ListEvent):void
        {
            if (text == null) return;
            for each (var rule:Object in CHOICES)
            {
                var list:Object = lists[rule.list].menu;
                if (event.currentTarget != list || rule.choices.indexOf(list.selectedIndex) < 0 || !unmet(rule.needs)) continue;
                var needed:Object = content.getChildByName(rule.needs[0].name);
                needed.selectedIndex = rule.needs[0].choices[0];
                needed.validateNow();
            }
            update();
        }
    }
}
