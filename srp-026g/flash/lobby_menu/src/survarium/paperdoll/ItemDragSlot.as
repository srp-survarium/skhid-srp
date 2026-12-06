package survarium.paperdoll
{
   import flash.display.DisplayObject;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.events.DragEvent;
   import scaleform.clik.managers.DragManager;
   import scaleform.gfx.MouseEventEx;
   import survarium.constants.Events;
   import survarium.controls.ItemRendererCore;
   import survarium.controls.ListDragSlot;
   import survarium.data.ItemData;
   import survarium.interfaces.IPaperDollSlot;
   import survarium.constants.RendererState;
   
   public class ItemDragSlot extends ListDragSlot implements IPaperDollSlot
   {
      
      public var itemRenderer:ItemRendererCore;
      
      public var textFieldLabel:TextField;
      
      protected var _artifact:Boolean = false;
      
      protected var _label:String = "";
      
      protected var _highlighted:Boolean = false;
      
      protected var _isTemponary:Boolean = false;
      
      protected var statesEmpty:String = "empty_";
      
      protected var _realData:Object;
      
      protected var _rendererY:int;
      
      protected var _drawMultilineType:Boolean = false;
      
      protected var statesHighlighted:String = "highlighted_";
      
      protected var statesHighlightedEmpty:String = "highlighted_empty_";

      // What the slot was last told to look like (setState).
      private var _look:String = null;
      
      public function ItemDragSlot()
      {
         super();
      }
      
      public function set label(value:String) : void
      {
         if(_label == value)
         {
            return;
         }
         _label = value;
         invalidateState();
         invalidateData();
      }
      
      public function get label() : String
      {
         return this._label;
      }

      // The key the match's quick key of this place is bound to (docs/notes/quick-slots.md), in the
      // slot's top left corner; null or empty: none (no quick key reaches the place). A click on it
      // asks for another key (KEY_CLICK, bubbling: the paper doll opens its key picker); it starts
      // no drag of the slot's item.
      public static const KEY_CLICK:String = "quickKeyClick";

      private static const KEY_SIZE:int = 13;

      private static const KEY_PAD:int = 3;

      // A text wider than the slot (a long key's name, "Hold Backspace" for a place whose quick key
      // is a key's hold alone, exe patch 258) is a point smaller at a time, to this, so the badge
      // stays inside its own slot.
      private static const KEY_MIN_SIZE:int = 8;
      // The slot's own width, read before the badge is in it.
      private var _keyRoom:Number = 0;

      private var _keyBadge:Sprite;

      private var _keyText:TextField;

      // The text the badge shows (null: none shown).
      private var _keyLabel:String = null;

      public function set keyLabel(value:String) : void
      {
         if(value == "")
         {
            value = null;
         }
         if(value == this._keyLabel)
         {
            return;
         }
         this._keyLabel = value;
         if(value == null)
         {
            if(this._keyBadge)
            {
               this._keyBadge.visible = false;
            }
            return;
         }
         if(!this._keyBadge)
         {
            this._keyText = new TextField();
            this._keyText.defaultTextFormat = new TextFormat("Calibri",KEY_SIZE,0xE6E6E6,true);
            this._keyText.embedFonts = true;
            this._keyText.selectable = false;
            this._keyText.mouseEnabled = false;
            this._keyText.autoSize = TextFieldAutoSize.LEFT;
            this._keyBadge = new Sprite();
            this._keyBadge.mouseChildren = false;
            this._keyBadge.buttonMode = true;
            this._keyBadge.addEventListener(MouseEvent.MOUSE_DOWN,this.onKeyDown);
            this._keyBadge.addEventListener(MouseEvent.CLICK,this.onKeyClick);
            this._keyBadge.addChild(this._keyText);
            _keyRoom = this.getBounds(this).width;
            addChild(this._keyBadge);
         }
         this._keyText.text = value;
         var format:TextFormat = this._keyText.defaultTextFormat;
         for(var size:int = KEY_SIZE - 1; _keyRoom > 0 && size >= KEY_MIN_SIZE
            && this._keyText.textWidth + 4 * KEY_PAD + 2 > _keyRoom; size--)
         {
            format.size = size;
            this._keyText.setTextFormat(format);
         }
         var w:Number = Math.ceil(this._keyText.textWidth) + 2 * KEY_PAD + 2;
         var h:Number = Math.ceil(this._keyText.textHeight) + 2;
         this._keyText.x = KEY_PAD - 1;
         this._keyText.y = -1;
         this._keyBadge.graphics.clear();
         this._keyBadge.graphics.beginFill(0,0.6);
         this._keyBadge.graphics.drawRect(0,0,w,h);
         this._keyBadge.graphics.endFill();
         this._keyBadge.x = this._keyBadge.y = KEY_PAD;
         this._keyBadge.visible = true;
         addChild(this._keyBadge);
      }
      
      private function onKeyDown(e:MouseEvent) : void
      {
         e.stopPropagation();
      }

      private function onKeyClick(e:MouseEvent) : void
      {
         e.stopPropagation();
         dispatchEvent(new Event(KEY_CLICK,true));
      }

      // The badge's place in the slot (the key picker opens under it).
      public function get keyBadge() : DisplayObject
      {
         return this._keyBadge != null && this._keyBadge.visible ? this._keyBadge : null;
      }

      public function get artifact() : Boolean
      {
         return this._artifact;
      }
      
      public function set artifact(value:Boolean) : void
      {
         _artifact = value;
      }
      
      public function get highlighted() : Boolean
      {
         return this._highlighted;
      }
      
      public function set highlighted(value:Boolean) : void
      {
         _highlighted = value;
         if(enabled || value)
         {
            this.setState("out");
         }
         else
         {
            this.setState("disabled");
         }
      }
      
      override public function get data() : Object
      {
         return _data;
      }
      
      override public function set data(value:Object) : void
      {
         if(_data != value && value && selected)
         {
            _data = value;
            addEventListener(Event.RENDER,this.onResetClick);
         }
         else
         {
            _data = value;
         }
         // an item given: its look is set with it, whatever the state was
         this._look = null;
         this.setState(_state);
         invalidateData();
      }
      
      public function hover(value:Boolean = true) : void
      {
         if(selected)
         {
            return;
         }
         this.setState(value ? "over" : "out");
      }
      
      public function hideContent(hide:Boolean, full:Boolean) : void
      {
         var itemAlpha:Number = full ? 0 : (hide ? 0.5 : 1);
      }
      
      public function drawMultilineType(value:Boolean) : void
      {
         _drawMultilineType = value;
      }
      
      override public function setData(data:Object) : void
      {
         _isTemponary = false;
         _realData = null;
         this.data = data;
      }
      
      public function reset() : void
      {
         this.data = this._realData;
      }
      
      public function isTemponary() : Boolean
      {
         return this._isTemponary;
      }
      
      public function dropSlot(full:Boolean = true) : void
      {
         if(!this.data)
         {
            return;
         }
         _realData = _data as ItemData;
         this.data = null;
         _isTemponary = true;
         dispatchEvent(new Event(Events.DROPED_IN));
      }
      
      override public function handleDragStartEvent(e:DragEvent) : void
      {
         this.setState("over");
         this.data = null;
         dispatchEvent(new Event(Events.DROPED_IN));
      }
      
      override public function handleDragEndEvent(e:DragEvent, wasValidDrop:Boolean) : void
      {
         this.data = e.dragData;
         if(e.dropTarget == null || e.dropTarget is IPaperDollSlot || !wasValidDrop && e.dropTarget != null && !(e.dropTarget is IPaperDollSlot))
         {
            this.dropSlot(false);
         }
      }
      
      override public function handleDropEvent(e:DragEvent) : Boolean
      {
         if(enabled == false || !e.dropTarget)
         {
            return false;
         }
         trace("relocateFabrica:DROP_IN",name);
         dispatchEvent(new Event(Events.DROP_IN));
         _realData = _data as ItemData;
         _isTemponary = true;
         this.data = (e.dragData as ItemData).clone();
         dispatchEvent(new Event(Events.DROPED_IN));
         return true;
      }
      
      override public function toString() : String
      {
         return "[ItemDragSlot " + name + "]";
      }
      
      protected function trace_relocate(items:Array) : void
      {
         trace("trace_relocate",items.length);
         var i:int = 0;
         while(i < items.length)
         {
            trace("items is:",items[i].profile,items[i].id,items[i].dict_id,"sr:",items[i].sourceSlot,"tg:",items[i].targetSlot,items[i].count);
            i++;
         }
      }
      
      override protected function handleMouseUp(e:MouseEvent) : void
      {
         this.setState("up");
         super.handleMouseUp(e);
      }
      
      override protected function handleMouseDown(e:MouseEvent) : void
      {
         this.setState("down");
         var sfEvent:MouseEventEx = e as MouseEventEx;
         var mouseIdx:uint = sfEvent == null ? 0 : sfEvent.mouseIdx;
         var btnIdx:uint = sfEvent == null ? MouseEventEx.LEFT_BUTTON : sfEvent.buttonIdx;
         if(DragManager.inDrag() || !enabled || btnIdx != MouseEventEx.LEFT_BUTTON)
         {
            return;
         }
         if(dragEnabled)
         {
            stage.addEventListener(MouseEvent.MOUSE_UP,this.handleMouseUp,false,0,true);
            stage.addEventListener(MouseEvent.MOUSE_MOVE,handleMouseMove,false,0,true);
            _mouseDownX = mouseX;
            _mouseDownY = mouseY;
         }
      }
      
      protected function onResetClick(e:Event) : void
      {
         removeEventListener(Event.RENDER,this.onResetClick);
         dispatchEvent(new Event(Events.DROP_IN));
      }
      
      // A worn tank can share the picture of an empty pocket. Drag and equip still see
      // the pocket's real data, so the player can fill it without taking the tank off.
      // The slot draws its own copy: an icon has one parent, and the back slot draws the item's.
      private var _quickPreview:ItemData;

      // The item the copy was made of: the same one again is the same picture.
      private var _quickPreviewOf:ItemData;

      public function set quickPreview(item:ItemData) : void
      {
         if(item == this._quickPreviewOf)
         {
            return;
         }
         this._quickPreviewOf = item;
         this._quickPreview = item != null ? item.clone() : null;
         invalidateData();
      }

      public function get quickPreview() : ItemData
      {
         return this._quickPreview;
      }

      override protected function updateSlot() : void
      {
         var _data:ItemData = this._data != null ? this._data as ItemData : this._quickPreview;
         trace("ItemDragSlot::updateData",name,_data);
         if(_data)
         {
            _content = _data.icon;
            contentCanvas.visible = false;
         }
         else
         {
            _content = null;
         }
         if(this.itemRenderer)
         {
            this.itemRenderer.data = _data;
            this.itemRenderer.invalidateData();
            this.itemRenderer.validateNow();
         }
      }
      
      override protected function updateSlotState() : void
      {
         trace("updateSlotState",this.itemRenderer);
         if(this.itemRenderer)
         {
            this.itemRenderer.updateState(_selected || _state == "over" ? RendererState.ACTIVE : RendererState.NORMAL);
            this.itemRenderer.y = this._rendererY + (_state == "down" ? 1 : 0);
         }
      }
      
      protected function getStatePrefix() : String
      {
         if(!_data)
         {
            return this._highlighted ? this.statesHighlightedEmpty : this.statesEmpty;
         }
         if(_selected || _state == "over" && this._highlighted)
         {
            return "";
         }
         return this._highlighted || _selected ? this.statesHighlighted : "";
      }
      
      override protected function setState(state:String) : void
      {
         _state = state;
         var states:Array = _stateMap[state];
         var prefix:String = this.getStatePrefix();
         trace("IDS::setState",state,prefix);
         if(states == null || states.length == 0)
         {
            return;
         }
         var sl:uint = states.length;
         var j:uint = 0;
         var thisLabel:String;
         while(j < sl)
         {
            thisLabel = prefix + states[j];
            if(_labelHash[thisLabel])
            {
               // The slot's frame and its item's look come from the frame's label, the state and
               // whether the slot is chosen: the same ones again draw nothing (the paper doll sets
               // every slot's state at a drag's end, a lock, a choice dropped).
               var look:String = thisLabel + "|" + state + "|" + _selected;
               if(look == this._look)
               {
                  return;
               }
               this._look = look;
               _newFrame = thisLabel;
               invalidateState();
               return;
            }
            j++;
         }
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         this.setState("up");
         if(this.itemRenderer)
         {
            _rendererY = this.itemRenderer.y;
         }
      }
      
      override protected function draw() : void
      {
         super.draw();
         if(this._keyBadge)
         {
            // over what the state's frame put on the slot
            addChild(this._keyBadge);
         }
         if(!_data && isInvalid(InvalidationType.STATE) && this.textFieldLabel)
         {
            this.textFieldLabel.text = this.label;
         }
      }
   }
}

