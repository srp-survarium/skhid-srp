package
{
   import flash.display.MovieClip;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextFormat;
   import scaleform.clik.controls.ButtonBar;
   import survarium.buttons.ButtonNoResize;

   public dynamic class InventoryTabButton extends ButtonNoResize
   {
      public var back:MovieClip;

      public function InventoryTabButton()
      {
         super();
         constraintsDisabled = true;
         // The 0.21 timeline swaps the backing at selected_up. Its later
         // toggle and keyboard frames still carry that same backing, even
         // after deselection. Let CLIK choose up or selected_up instead.
         _stateMap.toggle = _stateMap.kb_selecting = _stateMap.up;
         _stateMap.selecting = _stateMap.over;
         _stateMap.kb_down = _stateMap.down;
         _stateMap.kb_release = _stateMap.out;
         back.stop();
         for(var i:int = 9; i < totalFrames; i += 10) addFrameScript(i,stop);
      }

      override protected function draw() : void
      {
         super.draw();
         var tabs:ButtonBar = owner as ButtonBar;
         if(textField)
         {
            // Standalone preview tabs retain their original pitch.
            textField.width = tabs ? 142 : 88;
            textField.y = 2;
            var format:TextFormat = new TextFormat("Calibri",15,selected ? 0xffd18a : 0xe1e1e1,true,null,null,null,null,"center");
            textField.embedFonts = true;
            textField.defaultTextFormat = format;
            textField.setTextFormat(format);
         }
         if(!tabs || !back) return;
         // The diagonal is decorative. A press on a neighbouring caption
         // always activates that tab, including while the bevel overlaps.
         if(!hitArea)
         {
            var area:Sprite = new Sprite();
            area.mouseEnabled = false;
            area.graphics.beginFill(0,.01);
            area.graphics.drawRect(0,0,tabs.buttonWidth + tabs.spacing,27);
            area.graphics.endFill();
            addChildAt(area,0);
            hitArea = area;
         }
         if(selected && parent && parent.getChildIndex(this) != parent.numChildren - 1)
            parent.setChildIndex(this,parent.numChildren - 1);
         // The full face is 110 px, its short bevel ends at 98. Keep
         // both proportional so the short edge reaches the next tab.
         back.scaleX = (tabs.buttonWidth + tabs.spacing) / 98;
         for(var i:int = 0; i < numChildren; ++i)
         {
            var highlight:Shape = getChildAt(i) as Shape;
            if(highlight) highlight.scaleX = back.scaleX;
         }
         // The selected tab has its own one-frame backing. The four
         // unselected backs join at a different angle before the selection.
         if(back.totalFrames == 1) return;
         var index:int = tabs.dataProvider.indexOf(data);
         var before:Boolean = tabs.selectedIndex == index + 1;
         back.gotoAndStop(index == 0 ? (before ? 2 : 1) : (before ? 3 : 4));
      }
   }
}
