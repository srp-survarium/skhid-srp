package survarium.buttons
{
   import flash.display.DisplayObject;
   import flash.display.Sprite;
   import flash.events.MouseEvent;
   import survarium.core.Icon;
   import survarium.data.IconContainer;
   import survarium.debug.Logger;
   
   public class FactionToggleButton extends ButtonClick
   {
      
      private static var ic:IconContainer;
      
      public var container:Sprite;
      
      private var uIcon:Icon;
      
      private var oIcon:Icon;
      
      private var sIcon:Icon;
      
      private var pIcon:Icon;
      
      private var dIcon:Icon;
      
      protected var _content:DisplayObject;
      
      public function FactionToggleButton()
      {
         super();
         _tooltipRenderer = SrvProfileTipRenderer;
         preventAutosizing = true;
         if(!ic)
         {
            ic = IconContainer.getInstance("factionIconsBig");
         }
         doubleClickEnabled = true;
         addEventListener(MouseEvent.DOUBLE_CLICK,this.onDoubleClick);
      }
      
      private function onDoubleClick(param1:MouseEvent) : void
      {
         trace("FTB::onDoubleClick");
         parent.dispatchEvent(new MouseEvent(MouseEvent.DOUBLE_CLICK));
      }
      
      override public function set data(param1:Object) : void
      {
         super.data = param1;
         if(!_data || !ic)
         {
            return;
         }
         var _loc2_:int = _data.faction_id * 3;
         this.uIcon = ic.getIcon(_loc2_);
         this.oIcon = ic.getIcon(_loc2_ + 2);
         this.pIcon = ic.getIcon(_loc2_ + 1);
         this.dIcon = ic.getIcon(_loc2_ + 1);
         this.uIcon.visible = false;
         this.oIcon.visible = false;
         this.dIcon.visible = false;
         this.pIcon.visible = false;
         this.container.addChild(this.uIcon);
         this.container.addChild(this.pIcon);
         this.container.addChild(this.oIcon);
         this.container.addChild(this.dIcon);
      }
      
      protected function set content(param1:Icon) : void
      {
         Logger.log(this,String(selected) + _state);
         if(!param1)
         {
            return;
         }
         if(this._content)
         {
            this._content.visible = false;
         }
         this._content = param1;
         this._content.visible = true;
         this.container.mouseEnabled = false;
         mouseChildren = false;
      }
      
      override protected function changeFocus() : void
      {
         var _loc1_:String = null;
         if(!enabled)
         {
            return;
         }
         if(_focusIndicator == null)
         {
            setState(_mouseOver ? "over" : "out");
            if(_pressedByKeyboard && !_focused)
            {
               _pressedByKeyboard = false;
            }
         }
         else
         {
            if(_focusIndicator.totalframes == 1)
            {
               _focusIndicator.visible = _focused > 0;
            }
            else
            {
               _loc1_ = "state" + _focused;
               if(_focusIndicatorLabelHash[_loc1_])
               {
                  _newFocusIndicatorFrame = "state" + _focused;
               }
               else
               {
                  _newFocusIndicatorFrame = Boolean(_focused) || _displayFocus ? "show" : "hide";
               }
               invalidateState();
            }
            if(_pressedByKeyboard && !_focused)
            {
               setState("kb_release");
               _pressedByKeyboard = false;
            }
         }
      }
      
      override protected function updateText() : void
      {
         if(_data.enabled != undefined)
         {
            enabled = _data.enabled;
            if(_data.enabled)
            {
            }
         }
         if(!enabled)
         {
            this.content = this.oIcon;
         }
         else if(_state == "down" || selected)
         {
            this.content = this.oIcon;
         }
         else if(_state == "over")
         {
            this.content = this.pIcon;
         }
         else
         {
            this.content = this.uIcon;
         }
      }
   }
}

