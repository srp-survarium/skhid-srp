package survarium.buttons
{
   import flash.display.DisplayObject;
   import flash.display.Sprite;
   import survarium.core.Icon;
   import survarium.data.IconContainer;

   public class HomeTab extends ButtonClick
   {

      private static var ic:IconContainer;

      public var container:Sprite;

      private var uIcon:Icon;

      private var oIcon:Icon;

      private var sIcon:Icon;

      private var pIcon:Icon;

      private var dIcon:Icon;

      protected var _content:DisplayObject;

      public function HomeTab()
      {
         super();
         preventAutosizing = true;
         if(!ic)
         {
            ic = IconContainer.getInstance("topIcons");
         }
         this.container.x = 16;
         this.container.y = 10;
      }

      override protected function configUI() : void
      {
         super.configUI();
         constraintsDisabled = true;
         preventAutosizing = true;
         constraints.removeAllElements();
      }

      override public function set data(value:Object) : void
      {
         super.data = value;
         if(!_data || !ic)
         {
            return;
         }
         var first:int = (_data.icon - 1) * 4;
         while(this.container.numChildren) this.container.removeChildAt(0);
         this.uIcon = ic.getIcon(first);
         this.oIcon = ic.getIcon(first + 1);
         this.pIcon = ic.getIcon(first + 2);
         this.dIcon = ic.getIcon(first + 3);
         this.uIcon.visible = false;
         this.oIcon.visible = false;
         this.dIcon.visible = false;
         this.pIcon.visible = false;
         this.container.addChild(this.uIcon);
         this.container.addChild(this.pIcon);
         this.container.addChild(this.oIcon);
         this.container.addChild(this.dIcon);
         invalidateData();
      }

      protected function set content(value:Icon) : void
      {
         if(!value)
         {
            return;
         }
         if(this._content)
         {
            this._content.visible = false;
         }
         this._content = value;
         this._content.visible = true;
         this.container.mouseEnabled = false;
         mouseChildren = false;
      }

      override protected function changeFocus() : void
      {
         var labelText:String = null;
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
               labelText = "state" + _focused;
               if(_focusIndicatorLabelHash[labelText])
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
         if(!_data)
         {
            return;
         }
         if(_data.enabled != undefined)
         {
            enabled = _data.enabled;
         }
         var labelText:String = String(_data.name).toUpperCase();
         if(textField.text != labelText)
         {
            textField.text = labelText;
            textField.scaleX = 1;
            textField.width = Math.max(100,textField.textWidth + 6);
            textField.scaleX = 100 / textField.width;
            textField.x = 13;
         }
         if(!enabled)
         {
            this.content = this.dIcon;
         }
         else if(_state == "down" || selected)
         {
            this.content = this.pIcon;
         }
         else if(_state == "over")
         {
            this.content = this.oIcon;
         }
         else
         {
            this.content = this.uIcon;
         }
      }
   }
}
