package survarium.buttons
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.geom.ColorTransform;
   import scaleform.clik.constants.InvalidationType;
   import survarium.core.Icon;
   import survarium.data.IconContainer;
   
   public class TabToggleButton extends ButtonClick
   {
      
      public var container:Sprite;

      public var icon:MovieClip;

      protected var _iconY:int = 0;

      // 0.21's tab (the top menu's, WindowTabToggleButton of 0.21d): no `icon` in its timeline, its
      // medallion one of four pictures of the top icons (LobbyMenu_TopPanelIcons, a row a tab: up,
      // over, pressed, disabled) in its `container`, as 0.21's own TabToggleButton drew it.
      private static var topIcons:IconContainer;

      private var _states:Array;

      private var _shown:DisplayObject;

      public function TabToggleButton()
      {
         super();
         preventAutosizing = true;
         if(this.icon == null && this.container != null)
         {
            this.container.x = 16;
            this.container.y = 10;
         }
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         constraintsDisabled = true;
         preventAutosizing = true;
         constraints.removeAllElements();
         if(this.icon)
         {
            _iconY = this.icon.y;
         }
      }
      
      override public function set data(value:Object) : void
      {
         super.data = value;
         if(this.icon == null && this.container != null && _data != null)
         {
            if(topIcons == null)
            {
               topIcons = IconContainer.getInstance("topIcons");
            }
            while(this.container.numChildren)
            {
               this.container.removeChildAt(0);
            }
            this._states = [];
            this._shown = null;
            var first:int = (_data.icon - 1) * 4;
            for(var i:int = 0; i < 4; i++)
            {
               var picture:Icon = topIcons.getIcon(first + i);
               picture.visible = false;
               this.container.addChild(picture);
               this._states.push(picture);
            }
            this.container.mouseEnabled = false;
            mouseChildren = false;
         }
         invalidateData();
      }

      // 0.21's medallion for the state: up, over, pressed (and chosen), disabled.
      private function medallion() : void
      {
         var at:int = !enabled ? 3 : (_state == "down" || selected ? 2 : (_state == "over" ? 1 : 0));
         var picture:DisplayObject = this._states[at];
         if(picture != this._shown)
         {
            if(this._shown != null)
            {
               this._shown.visible = false;
            }
            picture.visible = true;
            this._shown = picture;
         }
      }
      
      override protected function changeFocus() : void
      {
         var frameLabel:String;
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
               frameLabel = "state" + _focused;
               if(_focusIndicatorLabelHash[frameLabel])
               {
                  _newFocusIndicatorFrame = "state" + _focused;
               }
               else
               {
                  _newFocusIndicatorFrame = _focused || _displayFocus ? "show" : "hide";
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
      
      override protected function draw() : void
      {
         if(_data && isInvalid(InvalidationType.DATA) && _data.enabled != undefined)
         {
            enabled = _data.enabled;
         }
         super.draw();
      }
      
      protected function getLabel() : String
      {
         return _data.index == undefined ? String(_data.name).toUpperCase() : String(_data.name);
      }
      
      override protected function updateText() : void
      {
         if(!_data)
         {
            return;
         }
         trace("TTB::updateText",textField,this.icon);
         var newLabel:String = this.getLabel();
         var tint:ColorTransform;
         if(textField.text != newLabel)
         {
            textField.text = newLabel;
         }
         if(this.icon == null)
         {
            if(this._states != null)
            {
               this.medallion();
            }
            return;
         }
         this.icon.gotoAndStop(_data.icon);
         this.icon.y = _state == "down" ? this._iconY + 1 : this._iconY;
         if(!enabled)
         {
            this.icon.transform.colorTransform = null;
            this.icon.alpha = 0.7;
         }
         else if(_state == "down" || selected)
         {
            this.icon.alpha = 1;
            tint = new ColorTransform(2.4,2.4,2.4);
            this.icon.transform.colorTransform = tint;
         }
         else if(_state == "over")
         {
            this.icon.alpha = 1;
            tint = new ColorTransform(2.4,2.4,2.4);
            this.icon.transform.colorTransform = tint;
         }
         else
         {
            tint = new ColorTransform(2,2,2);
            this.icon.transform.colorTransform = tint;
            this.icon.alpha = 0.7;
         }
      }
   }
}

