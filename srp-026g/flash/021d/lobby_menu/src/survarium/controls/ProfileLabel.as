package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.InteractiveObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import scaleform.clik.constants.InputValue;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.constants.NavigationCode;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ToolTip;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.ListData;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ComponentEvent;
   import scaleform.clik.events.InputEvent;
   import scaleform.clik.interfaces.IListItemRenderer;
   import scaleform.clik.ui.InputDetails;
   import scaleform.gfx.MouseEventEx;
   import survarium.data.LocalizationData;
   
   public class ProfileLabel extends ToolTip implements IListItemRenderer
   {
      
      public var btnShowD:Button;
      
      public var btnShowA:Button;
      
      public var lockDragStateChange:Boolean = false;
      
      public var constraintsDisabled:Boolean = false;
      
      public var preventAutosizing:Boolean = false;
      
      public var allowDeselect:Boolean = true;
      
      public var dragRegion:DragRegion;
      
      public var profileLabelDragEnabled:MovieClip;
      
      protected var _index:uint = 0;
      
      protected var _label:String;
      
      protected var _descr:String;
      
      protected var _content:Sprite;
      
      protected var _state:String;
      
      protected var _selectable:Boolean = true;
      
      protected var _selected:Boolean = false;
      
      protected var _autoSize:String = "none";
      
      protected var _pressedByKeyboard:Boolean = false;
      
      protected var _owner:UIComponent = null;
      
      protected var _newFrame:String;
      
      protected var _mouseDown:int = 0;
      
      protected var _stateMap:Object = {
         "up":["up"],
         "over":["over"],
         "down":["down"],
         "release":["release","over"],
         "out":["out","up"],
         "disabled":["disabled"],
         "selecting":["selecting","over"],
         "toggle":["toggle","up"],
         "kb_selecting":["kb_selecting","up"],
         "kb_release":["kb_release","out","up"],
         "kb_down":["kb_down","down"]
      };
      
      public var contentCanvas:Sprite;
      
      public var _labelName:TextField;
      
      protected var statesDefault:Vector.<String> = Vector.<String>([""]);
      
      protected var statesSelected:Vector.<String> = Vector.<String>(["selected_",""]);
      
      public function ProfileLabel()
      {
         super();
         buttonMode = true;
         if(!this.contentCanvas)
         {
            this.contentCanvas = new Sprite();
            addChild(this.contentCanvas);
         }
      }
      
      override protected function initialize() : void
      {
         super.initialize();
         tabEnabled = true;
      }
      
      public function get content() : Sprite
      {
         return this._content;
      }
      
      public function set content(param1:Sprite) : void
      {
         var _loc2_:Number = NaN;
         if(param1 != this._content)
         {
            if(this._content)
            {
               if(this.contentCanvas.contains(this._content))
               {
                  this.contentCanvas.removeChild(this._content);
               }
            }
            this._content = param1;
            if(this._content == null)
            {
               return;
            }
            if(this._content != this)
            {
               _loc2_ = Math.min(width / this._content.width,height / this._content.height,1);
               this._content.x = (width - this._content.width) / 2;
               this._content.y = (height - this._content.height) / 2;
               this.contentCanvas.mouseEnabled = false;
               this.contentCanvas.mouseChildren = false;
               this.contentCanvas.addChild(this._content);
               this._content.mouseEnabled = false;
               this._content.mouseChildren = false;
            }
         }
      }
      
      override public function get enabled() : Boolean
      {
         return super.enabled;
      }
      
      override public function set enabled(param1:Boolean) : void
      {
         var _loc2_:String = null;
         super.enabled = param1;
         mouseChildren = true;
         if(super.enabled)
         {
            _loc2_ = _displayFocus || Boolean(_focused) ? "over" : "up";
         }
         else
         {
            _loc2_ = "disabled";
         }
         this.setState(_loc2_);
      }
      
      public function get selectable() : Boolean
      {
         return this._selectable;
      }
      
      public function set selectable(param1:Boolean) : void
      {
         this._selectable = param1;
      }
      
      override public function get focusable() : Boolean
      {
         return _focusable;
      }
      
      override public function set focusable(param1:Boolean) : void
      {
      }
      
      public function get owner() : UIComponent
      {
         return this._owner;
      }
      
      public function set owner(param1:UIComponent) : void
      {
         this._owner = param1;
      }
      
      public function get state() : String
      {
         return this._state;
      }
      
      public function get selected() : Boolean
      {
         return this._selected;
      }
      
      public function set selected(param1:Boolean) : void
      {
         var _loc2_:Boolean = false;
         if(this._selected == param1)
         {
            return;
         }
         this._selected = param1;
         if(param1 == false && Boolean(this.btnShowA))
         {
            this.btnShowA.selected = false;
            this.btnShowD.selected = false;
         }
         trace("set selected:",param1,this.index);
         if(this.dragRegion)
         {
            this.dragRegion.mouseEnabled = param1;
            this.btnShowA.enabled = param1;
            this.btnShowD.enabled = param1;
         }
         if(this.enabled)
         {
            if(!_focused)
            {
               this.setState("toggle");
            }
            else
            {
               this.setState("selecting");
            }
            if(this.owner)
            {
               _loc2_ = this._selected && this.owner != null && this.checkOwnerFocused();
               this.setState(_loc2_ ? "selecting" : "toggle");
               displayFocus = _loc2_;
            }
         }
         else
         {
            this.setState("disabled");
         }
         validateNow();
         dispatchEvent(new Event(Event.SELECT));
      }
      
      public function get label() : String
      {
         return this._label;
      }
      
      public function set label(param1:String) : void
      {
         if(this._label == param1)
         {
            return;
         }
         this._label = param1;
         invalidateData();
      }
      
      public function get data() : Object
      {
         return _data;
      }
      
      public function set data(param1:Object) : void
      {
         if(_data == param1)
         {
            return;
         }
         _data = param1;
         invalidateData();
      }
      
      public function get autoSize() : String
      {
         return this._autoSize;
      }
      
      public function set autoSize(param1:String) : void
      {
         if(param1 == this._autoSize)
         {
            return;
         }
         this._autoSize = param1;
         invalidateData();
      }
      
      public function get index() : uint
      {
         return this._index;
      }
      
      public function set index(param1:uint) : void
      {
         this._index = param1;
      }
      
      override public function handleInput(param1:InputEvent) : void
      {
         if(param1.isDefaultPrevented())
         {
            return;
         }
         var _loc2_:InputDetails = param1.details;
         var _loc3_:uint = _loc2_.controllerIndex;
         switch(_loc2_.navEquivalent)
         {
            case NavigationCode.ENTER:
               if(_loc2_.value == InputValue.KEY_DOWN)
               {
                  this.handlePress(_loc3_);
                  param1.handled = true;
               }
               else if(_loc2_.value == InputValue.KEY_UP)
               {
                  if(this._pressedByKeyboard)
                  {
                     this.handleRelease(_loc3_);
                     param1.handled = true;
                  }
               }
         }
      }
      
      public function setListData(param1:ListData) : void
      {
         this.index = param1.index;
         this.selected = param1.selected;
      }
      
      public function setData(param1:Object) : void
      {
         this.data = param1;
      }
      
      override public function toString() : String
      {
         return "[Srv InventoryItemRenderer " + this.index + ", " + name + "]";
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         tabEnabled = _focusable && this.enabled && tabEnabled;
         tabChildren = false;
         if(this.btnShowD)
         {
            this.btnShowD.addEventListener(ButtonEvent.CLICK,this.showFilterButton);
         }
         if(this.btnShowA)
         {
            this.btnShowA.addEventListener(ButtonEvent.CLICK,this.showFilterButton);
         }
         addEventListener(MouseEvent.ROLL_OVER,this.handleMouseRollOver,false,0,true);
         addEventListener(MouseEvent.ROLL_OUT,this.handleMouseRollOut,false,0,true);
         addEventListener(MouseEvent.MOUSE_DOWN,this.handleMouseDown,false,0,true);
         addEventListener(MouseEvent.CLICK,this.handleMouseUp,false,0,true);
         addEventListener(MouseEvent.DOUBLE_CLICK,this.handleMouseUp,false,0,true);
         if(this.profileLabelDragEnabled)
         {
            this.profileLabelDragEnabled.mouseEnabled = false;
            this.profileLabelDragEnabled.visible = false;
         }
         if(this.dragRegion)
         {
            this.dragRegion.doubleClickEnabled = true;
         }
         addEventListener(InputEvent.INPUT,this.handleInput,false,0,true);
         focusTarget = this.owner;
         _focusable = tabEnabled = tabChildren = false;
         mouseChildren = true;
         if(this.btnShowD)
         {
            LocalizationData.addCallback(this.onLocal,"btn_paperdoll");
         }
      }
      
      protected function onLocal(param1:String) : void
      {
         this.btnShowD.data = {"name":LocalizationData.getName("btn_paperdoll")};
         this.btnShowA.data = {"name":LocalizationData.getName("btn_equipment")};
      }
      
      protected function showFilterButton(param1:ButtonEvent) : void
      {
         dispatchEvent(new MouseEvent(MouseEvent.CLICK,true,false,mouseX,mouseY,param1.target as InteractiveObject));
      }
      
      override protected function draw() : void
      {
         if(isInvalid(InvalidationType.STATE))
         {
            if(this._newFrame)
            {
               gotoAndPlay(this._newFrame);
               this._newFrame = null;
            }
            dispatchEvent(new ComponentEvent(ComponentEvent.STATE_CHANGE));
            invalidate(InvalidationType.DATA);
         }
         if(isInvalid(InvalidationType.DATA))
         {
            this.updateText();
         }
      }
      
      protected function checkOwnerFocused() : Boolean
      {
         var _loc2_:Object = null;
         var _loc1_:Boolean = false;
         if(this.owner != null)
         {
            _loc1_ = this._owner.focused != 0;
            if(_loc1_ == 0)
            {
               _loc2_ = this._owner.focusTarget;
               if(_loc2_ != null)
               {
                  _loc1_ = _loc2_ != 0;
               }
            }
         }
         return _loc1_;
      }
      
      protected function calculateWidth() : Number
      {
         return actualWidth;
      }
      
      protected function alignForAutoSize() : void
      {
         var _loc1_:Number = NaN;
         var _loc3_:Number = NaN;
         var _loc4_:Number = NaN;
         if(!initialized || this._autoSize == TextFieldAutoSize.NONE)
         {
            return;
         }
         _loc1_ = _width;
         var _loc2_:Number = _width = this.calculateWidth();
         switch(this._autoSize)
         {
            case TextFieldAutoSize.RIGHT:
               _loc3_ = x + _loc1_;
               x = _loc3_ - _loc2_;
               break;
            case TextFieldAutoSize.CENTER:
               _loc4_ = x + _loc1_ * 0.5;
               x = _loc4_ - _loc2_ * 0.5;
         }
      }
      
      protected function updateText() : void
      {
         if(_data != null)
         {
            this.content = _data.icon;
            this._labelName.text = _data.label;
         }
         else
         {
            this.content = null;
            this._labelName.text = "";
         }
      }
      
      override protected function changeFocus() : void
      {
         if(!this.enabled)
         {
            return;
         }
         this.setState(Boolean(_focused) || _displayFocus ? "over" : "out");
         if(this._pressedByKeyboard && !_focused)
         {
            this._pressedByKeyboard = false;
         }
      }
      
      protected function handleMouseRollOver(param1:MouseEvent) : void
      {
         var _loc2_:MouseEventEx = param1 as MouseEventEx;
         var _loc3_:uint = _loc2_ == null ? 0 : _loc2_.mouseIdx;
         if(param1.buttonDown)
         {
            dispatchEvent(new ButtonEvent(ButtonEvent.DRAG_OVER));
            if(!this.enabled)
            {
               return;
            }
            if(this.lockDragStateChange && Boolean(this._mouseDown << _loc3_ & 1))
            {
               return;
            }
            if(Boolean(_focused) || _displayFocus)
            {
               this.setState("down");
            }
            else
            {
               this.setState("over");
            }
         }
         else
         {
            if(!this.enabled)
            {
               return;
            }
            if(!_focused && !_displayFocus)
            {
               this.setState("over");
            }
         }
      }
      
      protected function handleMouseRollOut(param1:MouseEvent) : void
      {
         var _loc2_:MouseEventEx = param1 as MouseEventEx;
         var _loc3_:uint = _loc2_ == null ? 0 : _loc2_.mouseIdx;
         if(param1.buttonDown)
         {
            dispatchEvent(new ButtonEvent(ButtonEvent.DRAG_OUT));
            if(Boolean(this._mouseDown & 1 << _loc3_))
            {
               if(stage != null)
               {
                  stage.addEventListener(MouseEvent.MOUSE_UP,this.handleReleaseOutside,false,0,true);
               }
            }
            if(this.lockDragStateChange || !this.enabled)
            {
               return;
            }
            if(Boolean(_focused) || _displayFocus)
            {
               this.setState("release");
            }
            else
            {
               this.setState("out");
            }
         }
         else
         {
            if(!this.enabled)
            {
               return;
            }
            if(!_focused && !_displayFocus)
            {
               this.setState("out");
            }
         }
      }
      
      protected function handleMouseDown(param1:MouseEvent) : void
      {
         var _loc5_:ButtonEvent = null;
         var _loc2_:MouseEventEx = param1 as MouseEventEx;
         var _loc3_:uint = _loc2_ == null ? 0 : _loc2_.mouseIdx;
         var _loc4_:uint = _loc2_ == null ? 0 : _loc2_.buttonIdx;
         if(_loc4_ != 0)
         {
            return;
         }
         this._mouseDown |= 1 << _loc3_;
         if(this.enabled)
         {
            this.setState("down");
            _loc5_ = new ButtonEvent(ButtonEvent.PRESS,true,false,_loc3_,_loc4_,false,false);
            dispatchEvent(_loc5_);
         }
      }
      
      protected function handleMouseUp(param1:MouseEvent) : void
      {
         if(!this.enabled)
         {
            return;
         }
         var _loc2_:MouseEventEx = param1 as MouseEventEx;
         var _loc3_:uint = _loc2_ == null ? 0 : _loc2_.mouseIdx;
         var _loc4_:uint = _loc2_ == null ? 0 : _loc2_.buttonIdx;
         if(_loc4_ != 0)
         {
            return;
         }
         this._mouseDown ^= 1 << _loc3_;
         this.setState("release");
         var _loc5_:ButtonEvent = new ButtonEvent(ButtonEvent.CLICK,true,false,_loc3_,_loc4_,false,false);
         dispatchEvent(_loc5_);
      }
      
      protected function handleReleaseOutside(param1:MouseEvent) : void
      {
         if(contains(param1.target as DisplayObject))
         {
            return;
         }
         var _loc2_:MouseEventEx = param1 as MouseEventEx;
         var _loc3_:uint = _loc2_ == null ? 0 : _loc2_.mouseIdx;
         var _loc4_:uint = _loc2_ == null ? 0 : _loc2_.buttonIdx;
         if(_loc4_ != 0)
         {
            return;
         }
         stage.removeEventListener(MouseEvent.MOUSE_UP,this.handleReleaseOutside,false);
         this._mouseDown ^= 1 << _loc3_;
         dispatchEvent(new ButtonEvent(ButtonEvent.RELEASE_OUTSIDE));
         if(!this.enabled)
         {
            return;
         }
         if(this.lockDragStateChange)
         {
            if(Boolean(_focused) || _displayFocus)
            {
               this.setState("release");
            }
            else
            {
               this.setState("kb_release");
            }
         }
      }
      
      protected function handlePress(param1:uint = 0) : void
      {
         if(!this.enabled)
         {
            return;
         }
         this._pressedByKeyboard = true;
         this.setState("down");
         var _loc2_:ButtonEvent = new ButtonEvent(ButtonEvent.PRESS,true,false,param1,0,true,false);
         dispatchEvent(_loc2_);
      }
      
      protected function handleRelease(param1:uint = 0) : void
      {
         if(!this.enabled)
         {
            return;
         }
         this.setState("release");
         this._pressedByKeyboard = false;
         var _loc2_:ButtonEvent = new ButtonEvent(ButtonEvent.CLICK,true,false,param1,0,true,false);
         dispatchEvent(_loc2_);
      }
      
      protected function setState(param1:String) : void
      {
         var _loc6_:String = null;
         var _loc7_:uint = 0;
         var _loc8_:uint = 0;
         var _loc9_:String = null;
         this._state = param1;
         var _loc2_:Vector.<String> = this.getStatePrefixes();
         var _loc3_:Array = this._stateMap[param1];
         if(_loc3_ == null || _loc3_.length == 0)
         {
            return;
         }
         var _loc4_:uint = _loc2_.length;
         var _loc5_:uint = 0;
         while(_loc5_ < _loc4_)
         {
            _loc6_ = _loc2_[_loc5_];
            _loc7_ = _loc3_.length;
            _loc8_ = 0;
            while(_loc8_ < _loc7_)
            {
               _loc9_ = _loc6_ + _loc3_[_loc8_];
               if(_labelHash[_loc9_])
               {
                  this._newFrame = _loc9_;
                  invalidateState();
                  return;
               }
               _loc8_++;
            }
            _loc5_++;
         }
      }
      
      protected function getStatePrefixes() : Vector.<String>
      {
         return this._selected ? this.statesSelected : this.statesDefault;
      }
   }
}

