package
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import scaleform.clik.controls.StatusIndicator;

   public dynamic class TopPanelPlayerProgressCh extends StatusIndicator
   {
      private static const LEVELS:Array = ["I","II","III","IV","V"];
      private var marks:Sprite = new Sprite();

      public function TopPanelPlayerProgressCh()
      {
         super();
         marks.name = "tierPoints";
         marks.mouseChildren = marks.mouseEnabled = false;
         addChild(marks);
      }

      // The base indicator interpolates to a fixed-size track. A separate
      // well for each point instead shows the actual cost to the next tier.
      override protected function updatePosition() : void {}

      public function showTiers(thresholds:Array, points:uint) : void
      {
         while(marks.numChildren) marks.removeChildAt(marks.numChildren - 1);
         for(var i:int = 0; i < LEVELS.length; i++)
         {
            var label:TextField = getChildByName("tier" + i) as TextField;
            var row:int = i + 1;
            label.visible = thresholds[row] != undefined;
            if(!label.visible) continue;
            label.text = LEVELS[i];
            var start:int = thresholds[row];
            label.alpha = points >= start ? 1 : .55;
            var next:int = row + 1;
            while(next < thresholds.length && thresholds[next] == undefined) next++;
            if(next == thresholds.length || next > LEVELS.length) continue;
            var count:int = thresholds[next] - start;
            if(count <= 0) continue;
            var spacing:int = Math.min(20,Math.floor(92 / count));
            for(var j:int = 0; j < count; j++)
            {
               var mark:SkillProgressIcon = new SkillProgressIcon();
               mark.name = "tier" + row + "point" + j;
               mark.x = 7;
               mark.y = i * 129 + 27 + j * spacing;
               mark.scaleX = 24 / 14;
               mark.scaleY = (spacing - 2) / 8;
               mark.mc_value.visible = points > start + j;
               marks.addChild(mark);
            }
         }
      }
   }
}
