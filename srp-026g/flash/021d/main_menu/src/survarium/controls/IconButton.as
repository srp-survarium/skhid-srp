package survarium.controls
{
   import flash.display.MovieClip;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.controls.ListItemRenderer;
   
   public class IconButton extends ListItemRenderer
   {
      
      public var icon_mc:MovieClip;
      
      public var back:MovieClip;
      
      public function IconButton()
      {
         super();
         this.back.stop();
         if(this.icon_mc)
         {
            _tooltipRenderer = SrvProfileTipRenderer;
         }
      }
      
      override protected function handleMouseRollOver(param1:MouseEvent) : void
      {
         super.handleMouseRollOver(param1);
         ExternalInterface.call("sound_play",1);
      }
      
      override protected function handleMouseRelease(param1:MouseEvent) : void
      {
         super.handleMouseRelease(param1);
         ExternalInterface.call("sound_play",0);
      }
      
      override protected function changeFocus() : void
      {
         super.changeFocus();
         if(focused)
         {
            (parent.parent as ButtonBar).invalidate(InvalidationType.SIZE);
         }
      }
      
      override public function set data(param1:Object) : void
      {
         _data = param1;
         invalidate(InvalidationType.DATA);
      }
      
      override public function set selected(param1:Boolean) : void
      {
         super.selected = param1;
         if(param1)
         {
            owner["dataProvider"].invalidate();
         }
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         constraintsDisabled = true;
         preventAutosizing = true;
      }
      
      override protected function draw() : void
      {
         super.draw();
      }
      
      override protected function updateText() : void
      {
         var _loc1_:uint = 0;
         var _loc2_:int = 0;
         var _loc3_:int = 0;
         if(_data)
         {
            _loc1_ = uint(owner["dataProvider"].length);
            _loc2_ = int(owner["selectedIndex"]);
            if(_data.index != undefined)
            {
               _loc3_ = _data.index - 1;
            }
            else
            {
               _loc3_ = int(this.index);
            }
            if(_loc1_ == 0 || _loc3_ == 0 && _loc2_ != _loc3_ + 1)
            {
               this.back.gotoAndStop(1);
            }
            else if(_loc3_ == 0 && _loc2_ == _loc3_ + 1)
            {
               this.back.gotoAndStop(2);
            }
            else if(_loc2_ == _loc3_ + 1)
            {
               this.back.gotoAndStop(3);
            }
            else if(_loc3_ != 0)
            {
               this.back.gotoAndStop(4);
            }
            if(this.icon_mc)
            {
               this.icon_mc.gotoAndStop(_data.index);
            }
         }
         if(Boolean(_data) && textField != null)
         {
            textField.text = _data.name;
            if(_data.color)
            {
               textField.textColor = _data.color;
            }
         }
      }
   }
}

